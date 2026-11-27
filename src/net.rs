//! Everything that goes over Wi-Fi.
//!
//! - Joining the saved Wi-Fi network. If there is none, or it can't be
//!   reached, the robot opens its own hotspot with a setup page where a
//!   network is chosen and its password entered.
//! - Staying connected to the robot's website, which sends the settings and
//!   says when to celebrate.
//! - Remembering the Wi-Fi details and settings in flash.
//!
//! The rest of the program talks to this through `settings()`, `EVENTS`,
//! `setup_mode()` and `link()`.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use core::net::Ipv4Addr;
use core::sync::atomic::{AtomicBool, Ordering};

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_net::dns::DnsQueryType;
use embassy_net::tcp::TcpSocket;
use embassy_net::udp::{PacketMetadata, UdpSocket};
use embassy_net::{IpAddress, IpEndpoint, Ipv4Cidr, Runner, Stack, StackResources, StaticConfigV4};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::channel::Channel;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Instant, Timer, with_timeout};
use embedded_io_async::{Read, Write};
use embedded_tls::{Aes128GcmSha256, TlsConfig, TlsConnection, TlsContext, UnsecureProvider};
use esp_bootloader_esp_idf::partitions::{
    DataPartitionSubType, PARTITION_TABLE_MAX_LEN, PartitionType, read_partition_table,
};
use esp_hal::peripherals::{FLASH, WIFI};
use esp_hal::rng::Rng;
use esp_radio::wifi::ap::AccessPointConfig;
use esp_radio::wifi::scan::ScanConfig;
use esp_radio::wifi::sta::{ScanMethod, StationConfig};
use esp_radio::wifi::{
    AuthenticationMethod, AuthenticationMethodConfig, Config, ControllerConfig, Interface,
    WifiController,
};
use esp_storage::FlashStorage;
use log::{info, warn};

use crate::hotspot::{self, Leases, ROBOT_IP};
use crate::logos::LOGOS;
use crate::store::{self, NO_CLUB, RECORD_LEN, Ring, Settings, Wifi};
use crate::{web, ws};

/// The robot's website. `ROBOT_DEV_SERVER=192.168.1.20:8787` at build time
/// points the robot at a test copy on the local network instead (no
/// encryption).
const SERVER_HOST: &str = "papa-fcb.flos.life";
const SERVER_PORT: u16 = 443;
const DEV_SERVER: Option<&str> = option_env!("ROBOT_DEV_SERVER");
/// The key that proves to the website that this is the robot.
const ROBOT_KEY: &str = include_str!("../robot.key");
const FIRMWARE: &str = "1";

/// The robot's own hotspot, opened when it can't join a Wi-Fi network.
pub const HOTSPOT_NAME: &str = "Bayern-Robot";
pub const HOTSPOT_PASSWORD: &str = "miasanmia";

const SETUP_PAGE: &str = include_str!("../web/setup.html");

/// How long to keep trying the saved network after power-up before opening
/// the hotspot.
const JOIN_TRIES: u32 = 4;
const JOIN_TIMEOUT: Duration = Duration::from_secs(15);
/// In setup mode, how often to try the saved network again (in case the
/// router was only switched off for a while).
const RETRY_SAVED_EVERY: Duration = Duration::from_secs(180);

/// The robot says "ping" this often; the website answers "pong".
const HEARTBEAT: Duration = Duration::from_secs(25);
/// Without any word from the website for this long, connect afresh.
const SILENCE_LIMIT: Duration = Duration::from_secs(70);

/// Things the website asks the robot to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Celebrate,
    ShowQr,
    /// Play this song from the SD card.
    Play(u8),
    /// Stop the music and the celebration.
    Stop,
    /// The birthday song with everything that goes with it.
    Birthday,
}

pub static EVENTS: Channel<CriticalSectionRawMutex, Event, 8> = Channel::new();

static SETTINGS: Mutex<CriticalSectionRawMutex, Cell<Settings>> =
    Mutex::new(Cell::new(Settings::new(NO_CLUB)));
static SETUP_MODE: AtomicBool = AtomicBool::new(false);
static WEBSITE_REACHED: AtomicBool = AtomicBool::new(false);
static FRESH_WIFI: AtomicBool = AtomicBool::new(false);
static LINK: Mutex<CriticalSectionRawMutex, RefCell<String>> =
    Mutex::new(RefCell::new(String::new()));
static CLOCK: Mutex<CriticalSectionRawMutex, Cell<Option<Clock>>> = Mutex::new(Cell::new(None));
static WEATHER: Mutex<CriticalSectionRawMutex, RefCell<Option<Weather>>> =
    Mutex::new(RefCell::new(None));

/// The time, if the website has told it since the robot was switched on.
pub fn clock() -> Option<Clock> {
    CLOCK.lock(Cell::get)
}

/// The weather, if the website has told it since the robot was switched on.
pub fn weather() -> Option<Weather> {
    WEATHER.lock(|weather| weather.borrow().clone())
}

/// The current settings.
pub fn settings() -> Settings {
    SETTINGS.lock(Cell::get)
}

/// True while the robot's own hotspot and setup page are open.
pub fn setup_mode() -> bool {
    SETUP_MODE.load(Ordering::Relaxed)
}

/// True while the robot is connected to its website.
/// True from the moment someone has entered Wi-Fi details until the robot
/// has celebrated being online with them (see `greeted`).
pub fn fresh_wifi() -> bool {
    FRESH_WIFI.load(Ordering::Relaxed)
}

/// Call once the robot has celebrated its new Wi-Fi, so it only does so once.
pub fn greeted() {
    FRESH_WIFI.store(false, Ordering::Relaxed);
    let _ = SAVES.try_send(Save::Greeted);
}

pub fn website_reached() -> bool {
    WEBSITE_REACHED.load(Ordering::Relaxed)
}

/// The control page's address, as told by the website ("" until then).
pub fn link() -> String {
    LINK.lock(|link| link.borrow().clone())
}

/// A Wi-Fi network found nearby.
struct Network {
    name: String,
    signal: i8,
    locked: bool,
}

static NETWORKS: Mutex<CriticalSectionRawMutex, RefCell<Vec<Network>>> =
    Mutex::new(RefCell::new(Vec::new()));
static SAVED_NAME: Mutex<CriticalSectionRawMutex, RefCell<String>> =
    Mutex::new(RefCell::new(String::new()));
static RESCAN: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// Things to write to flash.
enum Save {
    /// New Wi-Fi details: save them and restart to join that network.
    Wifi(Wifi),
    /// The settings changed.
    Settings,
    /// The robot has been online with newly entered Wi-Fi details.
    Greeted,
}

static SAVES: Channel<CriticalSectionRawMutex, Save, 4> = Channel::new();

macro_rules! make_static {
    ($t:ty, $value:expr) => {{
        static CELL: static_cell::StaticCell<$t> = static_cell::StaticCell::new();
        CELL.uninit().write($value)
    }};
}

/// Starts everything. Returns the connection to the home network, from
/// which the robot's address there can be read.
pub fn start(spawner: Spawner, wifi: WIFI<'static>, flash: FLASH<'static>) -> Stack<'static> {
    // What we remember from before the power went off.
    let mut flash = FlashStorage::new(flash);
    let flash_at = storage_offset(&mut flash);
    let mut record = [0u8; RECORD_LEN];
    let remembered = flash
        .read(flash_at, &mut record)
        .ok()
        .and_then(|()| store::unpack(&record, LOGOS.len() as u8));
    let (saved_wifi, saved_settings) = remembered.unwrap_or_else(|| {
        let dortmund = LOGOS
            .iter()
            .position(|(name, _)| *name == "borussia-dortmund");
        (None, Settings::new(dortmund.map_or(NO_CLUB, |at| at as u8)))
    });
    SETTINGS.lock(|settings| settings.set(saved_settings));
    FRESH_WIFI.store(
        saved_wifi.as_ref().is_some_and(|wifi| wifi.fresh),
        Ordering::Relaxed,
    );
    info!(
        "saved Wi-Fi: {:?}",
        saved_wifi.as_ref().map(|wifi| wifi.name.as_str())
    );

    let home = saved_wifi.as_ref().and_then(station_config);
    if let Some(wifi) = &saved_wifi {
        SAVED_NAME.lock(|name| name.borrow_mut().clone_from(&wifi.name));
    }
    // With a network to join, start as a plain client; the hotspot is only
    // opened if joining fails. Without one, open the hotspot straight away.
    let first_config = match &home {
        Some(home) => Config::Station(home.clone()),
        None => Config::AccessPointStation(StationConfig::default(), hotspot_config()),
    };
    SETUP_MODE.store(home.is_none(), Ordering::Relaxed);
    let hotspot_device = Interface::access_point();
    let home_device = Interface::station();
    let controller = WifiController::new(
        wifi,
        ControllerConfig::default().with_initial_config(first_config),
    )
    .expect("Wi-Fi did not start");

    let rng = Rng::new();
    let seed = (rng.random() as u64) << 32 | rng.random() as u64;
    let robot_ip = Ipv4Addr::from(ROBOT_IP);
    let (hotspot_stack, hotspot_runner) = embassy_net::new(
        hotspot_device,
        embassy_net::Config::ipv4_static(StaticConfigV4 {
            address: Ipv4Cidr::new(robot_ip, 24),
            gateway: Some(robot_ip),
            dns_servers: Default::default(),
        }),
        make_static!(StackResources<8>, StackResources::new()),
        seed,
    );
    let (home_stack, home_runner) = embassy_net::new(
        home_device,
        embassy_net::Config::dhcpv4(Default::default()),
        make_static!(StackResources<8>, StackResources::new()),
        !seed,
    );

    spawner.spawn(wifi_task(controller, home).unwrap());
    spawner.spawn(network_task(hotspot_runner).unwrap());
    spawner.spawn(network_task(home_runner).unwrap());
    spawner.spawn(address_task(hotspot_stack).unwrap());
    spawner.spawn(name_task(hotspot_stack).unwrap());
    // Several listeners on each network: a browser opens a few connections
    // at once, and one that finds nobody listening is refused.
    for _ in 0..PAGE_LISTENERS {
        spawner.spawn(setup_page_task(hotspot_stack, true).unwrap());
        spawner.spawn(setup_page_task(home_stack, false).unwrap());
    }
    spawner.spawn(website_task(home_stack).unwrap());
    spawner.spawn(storage_task(flash, flash_at, saved_wifi).unwrap());
    home_stack
}

/// Where in flash our record lives: the start of the "nvs" area that the
/// standard layout reserves for saved data.
fn storage_offset(flash: &mut FlashStorage<'_>) -> u32 {
    const USUAL: u32 = 0x9000;
    let mut table = vec![0u8; PARTITION_TABLE_MAX_LEN];
    read_partition_table(flash, &mut table)
        .ok()
        .and_then(|table| {
            table
                .find_partition(PartitionType::Data(DataPartitionSubType::Nvs))
                .ok()
                .flatten()
        })
        .map_or(USUAL, |area| area.offset())
}

fn station_config(wifi: &Wifi) -> Option<StationConfig> {
    let authentication = if wifi.password.is_empty() {
        AuthenticationMethodConfig::Open
    } else {
        AuthenticationMethodConfig::Wpa2Personal(wifi.password.as_str().try_into().ok()?)
    };
    Some(
        StationConfig::default()
            .with_ssid(wifi.name.as_str().try_into().ok()?)
            .with_authentication(authentication)
            // Look on every channel and join the strongest transmitter. The
            // quick way takes the first one found, which in a home with
            // several may be one too far away to hold a connection.
            .with_scan_method(ScanMethod::AllChannels),
    )
}

fn hotspot_config() -> AccessPointConfig {
    AccessPointConfig::default()
        .with_ssid(HOTSPOT_NAME.try_into().expect("hotspot name fits"))
        .with_authentication(AuthenticationMethodConfig::Wpa2Personal(
            HOTSPOT_PASSWORD.try_into().expect("hotspot password fits"),
        ))
}

/// Joins the saved network and keeps it joined; falls back to the hotspot.
#[embassy_executor::task]
async fn wifi_task(mut controller: WifiController<'static>, home: Option<StationConfig>) {
    if home.is_some() {
        let mut joined = false;
        for attempt in 1..=JOIN_TRIES {
            match with_timeout(JOIN_TIMEOUT, controller.connect_async()).await {
                Ok(Ok(_)) => {
                    joined = true;
                    break;
                }
                failed => warn!("joining Wi-Fi, try {attempt}: {failed:?}"),
            }
            Timer::after(Duration::from_secs(2)).await;
        }
        if joined {
            info!("joined the Wi-Fi");
            // Stay on this network for as long as the power is on. A router
            // that is gone for good is dealt with at the next power-up.
            loop {
                let _ = controller.wait_for_disconnect_async().await;
                warn!("lost the Wi-Fi, joining again");
                while !matches!(
                    with_timeout(JOIN_TIMEOUT, controller.connect_async()).await,
                    Ok(Ok(_))
                ) {
                    Timer::after(Duration::from_secs(5)).await;
                }
            }
        }
        info!("could not join the saved Wi-Fi; opening the hotspot");
        let both = Config::AccessPointStation(home.clone().unwrap_or_default(), hotspot_config());
        if let Err(error) = controller.set_config(&both) {
            warn!("opening the hotspot: {error:?}");
        }
    }

    SETUP_MODE.store(true, Ordering::Relaxed);
    loop {
        match controller
            .scan_async(&ScanConfig::default().with_max(20))
            .await
        {
            Ok(found) => {
                let mut networks: Vec<Network> = Vec::new();
                for point in found {
                    let name = point.ssid.as_str();
                    if name.is_empty() || name == HOTSPOT_NAME {
                        continue;
                    }
                    // A network with several transmitters shows up once per
                    // transmitter; keep the strongest.
                    match networks.iter_mut().find(|known| known.name == name) {
                        Some(known) => known.signal = known.signal.max(point.signal_strength),
                        None => networks.push(Network {
                            name: name.into(),
                            signal: point.signal_strength,
                            locked: !matches!(point.auth_method, Some(AuthenticationMethod::None)),
                        }),
                    }
                }
                networks.sort_unstable_by_key(|network| core::cmp::Reverse(network.signal));
                info!("found {} Wi-Fi networks", networks.len());
                NETWORKS.lock(|list| *list.borrow_mut() = networks);
            }
            Err(error) => warn!("looking for Wi-Fi networks: {error:?}"),
        }

        if let Either::Second(()) = select(RESCAN.wait(), Timer::after(RETRY_SAVED_EVERY)).await
            && home.is_some()
            && matches!(
                with_timeout(JOIN_TIMEOUT, controller.connect_async()).await,
                Ok(Ok(_))
            )
        {
            info!("the saved Wi-Fi is back; restarting to use it");
            Timer::after(Duration::from_millis(200)).await;
            esp_hal::system::software_reset();
        }
    }
}

#[embassy_executor::task(pool_size = 2)]
async fn network_task(mut runner: Runner<'static, Interface>) {
    runner.run().await
}

/// Hotspot: hands phones an address.
#[embassy_executor::task]
async fn address_task(stack: Stack<'static>) {
    let (mut rx_info, mut tx_info) = ([PacketMetadata::EMPTY; 4], [PacketMetadata::EMPTY; 4]);
    let (mut rx, mut tx) = ([0u8; 1536], [0u8; 1024]);
    let mut socket = UdpSocket::new(stack, &mut rx_info, &mut rx, &mut tx_info, &mut tx);
    socket.bind(67).expect("address port is free");
    let everyone = IpEndpoint::new(IpAddress::Ipv4(Ipv4Addr::BROADCAST), 68);
    let mut leases = Leases::new();
    let (mut request, mut reply) = ([0u8; 768], [0u8; 320]);
    loop {
        let Ok((len, _)) = socket.recv_from(&mut request).await else {
            continue;
        };
        if let Some(len) = hotspot::dhcp_reply(&request[..len], &mut leases, &mut reply) {
            let _ = socket.send_to(&reply[..len], everyone).await;
        }
    }
}

/// Hotspot: answers every "where is this website?" with the robot itself, so
/// phones open the setup page by themselves.
#[embassy_executor::task]
async fn name_task(stack: Stack<'static>) {
    let (mut rx_info, mut tx_info) = ([PacketMetadata::EMPTY; 4], [PacketMetadata::EMPTY; 4]);
    let (mut rx, mut tx) = ([0u8; 1024], [0u8; 1024]);
    let mut socket = UdpSocket::new(stack, &mut rx_info, &mut rx, &mut tx_info, &mut tx);
    socket.bind(53).expect("name port is free");
    let (mut query, mut reply) = ([0u8; 512], [0u8; 512]);
    loop {
        let Ok((len, from)) = socket.recv_from(&mut query).await else {
            continue;
        };
        if let Some(len) = hotspot::dns_reply(&query[..len], &mut reply) {
            let _ = socket.send_to(&reply[..len], from).await;
        }
    }
}

/// How many browser connections each network can take at the same time.
const PAGE_LISTENERS: usize = 3;

/// Serves the setup page: on the hotspot, and on the home network at the
/// robot's address (to move the robot to another Wi-Fi).
#[embassy_executor::task(pool_size = 2 * PAGE_LISTENERS)]
async fn setup_page_task(stack: Stack<'static>, on_hotspot: bool) {
    let (mut rx, mut tx) = ([0u8; 1024], [0u8; 2048]);
    let mut request = [0u8; 1024];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(8)));
        if socket.accept(80).await.is_err() {
            continue;
        }
        let _ = answer_request(&mut socket, &mut request, on_hotspot).await;
        // Hand over the rest of the answer, then free this listener quickly
        // for the next connection.
        socket.close();
        let _ = with_timeout(Duration::from_millis(400), socket.flush()).await;
        socket.abort();
        let _ = with_timeout(Duration::from_millis(100), socket.flush()).await;
    }
}

/// Reads one request and answers it. Err means the connection broke.
async fn answer_request(
    socket: &mut TcpSocket<'_>,
    buffer: &mut [u8],
    on_hotspot: bool,
) -> Result<(), ()> {
    // The request's first line and headers, then its body.
    let mut have = 0;
    let head_len = loop {
        if let Some(end) = web::head_end(&buffer[..have]) {
            break end;
        }
        if have == buffer.len() {
            return respond(socket, "431 Too Large", "text/plain", "", b"").await;
        }
        match socket.read(&mut buffer[have..]).await {
            Ok(0) | Err(_) => return Err(()),
            Ok(len) => have += len,
        }
    };
    let (head, rest) = buffer.split_at_mut(head_len);
    let Some(request) = core::str::from_utf8(head).ok().and_then(web::parse_head) else {
        return respond(socket, "400 Bad Request", "text/plain", "", b"").await;
    };
    if request.body_len > rest.len() {
        return respond(socket, "413 Too Large", "text/plain", "", b"").await;
    }
    let mut body_have = have - head_len;
    while body_have < request.body_len {
        match socket.read(&mut rest[body_have..request.body_len]).await {
            Ok(0) | Err(_) => return Err(()),
            Ok(len) => body_have += len,
        }
    }
    let body = core::str::from_utf8(&rest[..request.body_len]).unwrap_or("");

    match (request.method, request.path) {
        ("GET", "/") => {
            respond(
                socket,
                "200 OK",
                "text/html; charset=utf-8",
                "",
                SETUP_PAGE.as_bytes(),
            )
            .await
        }
        ("GET", "/networks") => {
            let json = networks_json();
            respond(socket, "200 OK", "application/json", "", json.as_bytes()).await
        }
        ("POST", "/rescan") => {
            RESCAN.signal(());
            respond(socket, "204 No Content", "text/plain", "", b"").await
        }
        ("POST", "/wifi") => {
            let wifi = web::form_value(body, "name").map(|name| Wifi {
                name,
                password: web::form_value(body, "password").unwrap_or_default(),
                fresh: true,
            });
            let usable =
                wifi.filter(|wifi| station_config(wifi).is_some() && !wifi.name.is_empty());
            let saved = usable.is_some_and(|wifi| SAVES.try_send(Save::Wifi(wifi)).is_ok());
            if saved {
                respond(socket, "200 OK", "text/plain", "", b"saved").await
            } else {
                respond(socket, "400 Bad Request", "text/plain", "", b"not usable").await
            }
        }
        // On the hotspot every other address leads to the setup page; that
        // is what makes phones pop up their "sign in to network" sheet.
        _ if on_hotspot => {
            let to = format!("Location: http://{}/\r\n", Ipv4Addr::from(ROBOT_IP));
            respond(socket, "302 Found", "text/plain", &to, b"").await
        }
        _ => respond(socket, "404 Not Found", "text/plain", "", b"not found").await,
    }
}

async fn respond(
    socket: &mut TcpSocket<'_>,
    status: &str,
    kind: &str,
    extra_headers: &str,
    body: &[u8],
) -> Result<(), ()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n{extra_headers}\r\n",
        body.len()
    );
    socket.write_all(head.as_bytes()).await.map_err(|_| ())?;
    socket.write_all(body).await.map_err(|_| ())?;
    socket.flush().await.map_err(|_| ())
}

fn networks_json() -> String {
    let mut json = String::from("{\"saved\":");
    SAVED_NAME.lock(|name| web::push_json_string(&mut json, &name.borrow()));
    json.push_str(",\"networks\":[");
    NETWORKS.lock(|networks| {
        for (i, network) in networks.borrow().iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            json.push_str("{\"name\":");
            web::push_json_string(&mut json, &network.name);
            json.push_str(&format!(
                ",\"signal\":{},\"locked\":{}}}",
                network.signal, network.locked
            ));
        }
    });
    json.push_str("]}");
    json
}

/// Writes to flash whatever the other tasks ask to be remembered.
#[embassy_executor::task]
async fn storage_task(mut flash: FlashStorage<'static>, at: u32, mut wifi: Option<Wifi>) {
    loop {
        let restart = match SAVES.receive().await {
            Save::Wifi(new) => {
                info!("saving Wi-Fi \"{}\"", new.name);
                wifi = Some(new);
                true
            }
            Save::Settings => false,
            Save::Greeted => {
                if let Some(wifi) = wifi.as_mut() {
                    wifi.fresh = false;
                }
                false
            }
        };
        // Always the latest settings, even if several changes queued up.
        match store::pack(wifi.as_ref(), &settings()) {
            Some(record) => {
                if let Err(error) = flash.write(at, &record) {
                    warn!("saving to flash: {error:?}");
                }
            }
            None => warn!("Wi-Fi details too long to save"),
        }
        if restart {
            // Give the setup page time to receive its answer.
            Timer::after(Duration::from_millis(1500)).await;
            esp_hal::system::software_reset();
        }
    }
}

/// Random numbers for the encrypted connection, from the chip's noise
/// source (which is truly random while the radio is on).
struct RadioRng(Rng);

impl rand_core::RngCore for RadioRng {
    fn next_u32(&mut self) -> u32 {
        self.0.random()
    }

    fn next_u64(&mut self) -> u64 {
        (self.0.random() as u64) << 32 | self.0.random() as u64
    }

    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        self.0.read(bytes);
    }

    fn try_fill_bytes(&mut self, bytes: &mut [u8]) -> Result<(), rand_core::Error> {
        self.0.read(bytes);
        Ok(())
    }
}

impl rand_core::CryptoRng for RadioRng {}

/// Keeps a connection to the robot's website open, for as long as there is
/// a network.
#[embassy_executor::task]
async fn website_task(stack: Stack<'static>) {
    let (mut rx, mut tx) = ([0u8; 4096], [0u8; 2048]);
    // Room for the largest encrypted piece the website may send.
    let mut sealed_in = [0u8; 16640];
    let mut sealed_out = [0u8; 4096];
    loop {
        stack.wait_config_up().await;
        let ended = website_session(stack, &mut rx, &mut tx, &mut sealed_in, &mut sealed_out).await;
        WEBSITE_REACHED.store(false, Ordering::Relaxed);
        info!("connection to the website ended: {ended:?}");
        Timer::after(Duration::from_secs(5)).await;
    }
}

async fn website_session(
    stack: Stack<'static>,
    rx: &mut [u8],
    tx: &mut [u8],
    sealed_in: &mut [u8],
    sealed_out: &mut [u8],
) -> Result<(), &'static str> {
    let (host, port, encrypted) = match DEV_SERVER.and_then(|server| server.split_once(':')) {
        Some((host, port)) => (
            host,
            port.parse().map_err(|_| "bad test server port")?,
            false,
        ),
        None => (SERVER_HOST, SERVER_PORT, true),
    };
    let address = match host.parse::<Ipv4Addr>() {
        Ok(address) => IpAddress::Ipv4(address),
        Err(_) => *stack
            .dns_query(host, DnsQueryType::A)
            .await
            .map_err(|_| "could not look up the website")?
            .first()
            .ok_or("the website has no address")?,
    };

    let mut socket = TcpSocket::new(stack, rx, tx);
    socket.set_timeout(Some(SILENCE_LIMIT + HEARTBEAT));
    socket
        .connect(IpEndpoint::new(address, port))
        .await
        .map_err(|_| "could not connect")?;

    if encrypted {
        let config = TlsConfig::new().with_server_name(host);
        let mut sealed: TlsConnection<'_, _, Aes128GcmSha256> =
            TlsConnection::new(socket, sealed_in, sealed_out);
        // The website's certificate is not checked: the robot has no clock
        // and no list of authorities. The connection is still encrypted, and
        // the worst an impostor could do is make the robot cheer.
        let provider = UnsecureProvider::new::<Aes128GcmSha256>(RadioRng(Rng::new()));
        sealed
            .open(TlsContext::new(&config, provider))
            .await
            .map_err(|_| "encryption handshake failed")?;
        talk_to_website(&mut sealed, host).await
    } else {
        talk_to_website(&mut socket, host).await
    }
}

/// The conversation with the website over an open connection.
async fn talk_to_website<S: Read + Write>(stream: &mut S, host: &str) -> Result<(), &'static str> {
    let rng = Rng::new();
    let mut nonce = [0u8; 16];
    rng.read(&mut nonce);
    let path = format!("/robot?key={}", ROBOT_KEY.trim());
    let opening = ws::opening_request(host, &path, nonce);
    stream
        .write_all(opening.as_bytes())
        .await
        .map_err(|_| "could not send")?;
    stream.flush().await.map_err(|_| "could not send")?;

    let mut received = [0u8; 1024];
    let mut have = 0;
    let head_len = loop {
        if let Some(end) = web::head_end(&received[..have]) {
            break end;
        }
        if have == received.len() {
            return Err("the website's answer was too long");
        }
        match stream.read(&mut received[have..]).await {
            Ok(0) | Err(_) => return Err("connection closed while opening"),
            Ok(len) => have += len,
        }
    };
    if !ws::opening_accepted(core::str::from_utf8(&received[..head_len]).unwrap_or("")) {
        return Err("the website turned the robot away");
    }
    received.copy_within(head_len..have, 0);
    have -= head_len;

    send(
        stream,
        &rng,
        ws::Kind::Text,
        format!("hello {FIRMWARE}").as_bytes(),
    )
    .await?;
    WEBSITE_REACHED.store(true, Ordering::Relaxed);
    info!("connected to the website");

    let mut last_heard = Instant::now();
    let mut next_heartbeat = Instant::now() + HEARTBEAT;
    loop {
        // Deal with every complete message received so far.
        loop {
            let frame = match ws::unpack(&received[..have], received.len() - 8) {
                ws::Unpacked::Frame(frame) => frame,
                ws::Unpacked::Incomplete => break,
                ws::Unpacked::TooLong => return Err("the website sent too long a message"),
            };
            let payload = &received[frame.payload.clone()];
            match frame.kind {
                ws::Kind::Text => handle_message(core::str::from_utf8(payload).unwrap_or("")),
                ws::Kind::Ping => {
                    let mut echo = [0u8; ws::MAX_SEND];
                    let len = payload.len().min(echo.len());
                    echo[..len].copy_from_slice(&payload[..len]);
                    send(stream, &rng, ws::Kind::Pong, &echo[..len]).await?;
                }
                ws::Kind::Close => return Err("the website closed the connection"),
                ws::Kind::Pong | ws::Kind::Other => {}
            }
            received.copy_within(frame.len..have, 0);
            have -= frame.len;
        }

        match select(
            stream.read(&mut received[have..]),
            Timer::at(next_heartbeat),
        )
        .await
        {
            Either::First(Ok(0)) | Either::First(Err(_)) => return Err("connection lost"),
            Either::First(Ok(len)) => {
                have += len;
                last_heard = Instant::now();
            }
            Either::Second(()) => {
                if last_heard.elapsed() > SILENCE_LIMIT {
                    return Err("the website went silent");
                }
                send(stream, &rng, ws::Kind::Text, b"ping").await?;
                next_heartbeat = Instant::now() + HEARTBEAT;
            }
        }
    }
}

async fn send<S: Write>(
    stream: &mut S,
    rng: &Rng,
    kind: ws::Kind,
    payload: &[u8],
) -> Result<(), &'static str> {
    let mut frame = [0u8; ws::MAX_SEND + 6];
    let len = ws::pack(kind, payload, rng.random().to_be_bytes(), &mut frame)
        .ok_or("message too long to send")?;
    stream
        .write_all(&frame[..len])
        .await
        .map_err(|_| "could not send")?;
    stream.flush().await.map_err(|_| "could not send")
}

/// Acts on one message from the website.
fn handle_message(message: &str) {
    let (word, rest) = message.split_once(' ').unwrap_or((message, ""));
    match word {
        "state" => {
            let old = settings();
            let new = settings_from(rest, old);
            if new != old {
                info!("new settings: {new:?}");
                SETTINGS.lock(|settings| settings.set(new));
                let _ = SAVES.try_send(Save::Settings);
            }
        }
        "link" => LINK.lock(|link| *link.borrow_mut() = rest.into()),
        "celebrate" => {
            let _ = EVENTS.try_send(Event::Celebrate);
        }
        "qr" => {
            let _ = EVENTS.try_send(Event::ShowQr);
        }
        "clock" => {
            if let Some(clock) = clock_from(rest, Instant::now()) {
                CLOCK.lock(|kept| kept.set(Some(clock)));
            }
        }
        "weather" => {
            if let Some(weather) = weather_from(rest) {
                WEATHER.lock(|kept| *kept.borrow_mut() = Some(weather));
            }
        }
        "play" => {
            if let Ok(track) = rest.trim().parse() {
                let _ = EVENTS.try_send(Event::Play(track));
            }
        }
        "stop" => {
            let _ = EVENTS.try_send(Event::Stop);
        }
        "birthday" => {
            let _ = EVENTS.try_send(Event::Birthday);
        }
        _ => {} // "pong", and anything a newer website may say
    }
}

/// The settings in a "state" message; anything missing or odd keeps its old
/// value.
fn settings_from(form: &str, old: Settings) -> Settings {
    let number = |name: &str, max: u8| {
        web::form_value(form, name)
            .and_then(|value| value.parse::<u8>().ok())
            .filter(|value| *value <= max)
    };
    let flag = |name: &str| web::form_value(form, name).map(|value| value == "1");
    Settings {
        goals: number("goals", store::MAX_GOALS).unwrap_or(old.goals),
        opponent: web::form_value(form, "opponent").map_or(old.opponent, |club| {
            LOGOS
                .iter()
                .position(|(name, _)| *name == club)
                .map_or(NO_CLUB, |at| at as u8)
        }),
        pages: web::form_value(form, "pages")
            .and_then(|names| store::pages_from_names(&names))
            .unwrap_or(old.pages),
        volume: number("volume", store::MAX_VOLUME).unwrap_or(old.volume),
        sound: flag("sound").unwrap_or(old.sound),
        lights: flag("lights").unwrap_or(old.lights),
        ring: web::form_value(form, "ring")
            .and_then(|name| Ring::from_name(&name))
            .unwrap_or(old.ring),
        colour: web::form_value(form, "colour")
            .and_then(|hex| colour_from(&hex))
            .unwrap_or(old.colour),
        brightness: number("bright", 100)
            .filter(|percent| *percent >= store::MIN_BRIGHTNESS)
            .unwrap_or(old.brightness),
    }
}

/// "dc052d" -> red, green, blue.
fn colour_from(hex: &str) -> Option<[u8; 3]> {
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// The time of day as the website last told it. The robot has no clock of
/// its own; it counts on from this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    /// When the website said so.
    pub told_at: Instant,
    /// Seconds since midnight at that moment.
    pub seconds: u32,
    /// Monday = 0.
    pub weekday: u8,
    pub day: u8,
    pub month: u8,
}

/// "<seconds since midnight> <weekday> <day> <month>"
fn clock_from(text: &str, now: Instant) -> Option<Clock> {
    let mut numbers = text.split(' ').map(|number| number.parse::<u32>().ok());
    let mut next = |below: u32| numbers.next().flatten().filter(|number| *number < below);
    Some(Clock {
        told_at: now,
        seconds: next(86_400)?,
        weekday: next(7)? as u8,
        day: next(32)? as u8,
        month: next(13)? as u8,
    })
}

/// The weather as the website last told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weather {
    /// Degrees Celsius, now.
    pub temperature: i8,
    /// What the sky is doing, as a WMO weather code.
    pub code: u8,
    pub day: bool,
    /// Today's highest and lowest temperature.
    pub high: i8,
    pub low: i8,
    pub place: String,
}

fn weather_from(form: &str) -> Option<Weather> {
    let degrees = |name: &str| {
        web::form_value(form, name)
            .and_then(|value| value.parse::<i16>().ok())
            .map(|value| value.clamp(-99, 99) as i8)
    };
    Some(Weather {
        temperature: degrees("temp")?,
        code: web::form_value(form, "code")?.parse().ok()?,
        day: web::form_value(form, "day").is_none_or(|day| day != "0"),
        high: degrees("high")?,
        low: degrees("low")?,
        place: web::form_value(form, "place").unwrap_or_default(),
    })
}
