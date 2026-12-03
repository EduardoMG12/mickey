//! Spike for #469, not shipped: takes the Wayland clipboard advertising
//! text without reading or holding it, and logs which process asks for
//! which type and when. `--secret` also offers KeePassXC's
//! `x-kde-passwordManagerHint`. Run: `cargo run --example lazy_clipboard
//! -- [--secret] [seconds]`.

#[cfg(target_os = "linux")]
fn main() {
    spike::run();
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("Wayland only; Windows has its own script on this branch");
}

#[cfg(target_os = "linux")]
mod spike {
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::time::{Duration, Instant};
    use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
    use wayland_client::{Connection, Dispatch, QueueHandle};
    use wayland_protocols_wlr::data_control::v1::client::{
        zwlr_data_control_device_v1::{self, ZwlrDataControlDeviceV1},
        zwlr_data_control_manager_v1::ZwlrDataControlManagerV1,
        zwlr_data_control_source_v1::{self, ZwlrDataControlSourceV1},
    };

    const TEXT: &str = "mickey-spike-469";

    struct State {
        seat: Option<WlSeat>,
        manager: Option<ZwlrDataControlManagerV1>,
        start: Instant,
        cancelled: bool,
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let secret = args.iter().any(|a| a == "--secret");
        let seconds = args
            .iter()
            .find_map(|a| a.parse::<u64>().ok())
            .unwrap_or(10);
        let connection = Connection::connect_to_env().expect("a Wayland session");
        let mut queue = connection.new_event_queue();
        let handle = queue.handle();
        connection.display().get_registry(&handle, ());
        let mut state = State {
            seat: None,
            manager: None,
            start: Instant::now(),
            cancelled: false,
        };
        queue.roundtrip(&mut state).unwrap();
        let (Some(seat), Some(manager)) = (state.seat.clone(), state.manager.clone()) else {
            eprintln!("no seat or no data-control on this compositor");
            return;
        };
        let device = manager.get_data_device(&seat, &handle, ());
        let source = manager.create_data_source(&handle, ());
        for mime in ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING", "TEXT", "STRING"] {
            source.offer(mime.into());
        }
        if secret {
            source.offer("x-kde-passwordManagerHint".into());
        }
        state.start = Instant::now();
        device.set_selection(Some(&source));
        println!("offered {TEXT:?} (secret hint: {secret}); watching {seconds} s");
        // The watch ends after `seconds`: no poll, so no unsafe here.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            println!("done");
            std::process::exit(0);
        });
        while !state.cancelled {
            queue.blocking_dispatch(&mut state).unwrap();
        }
        println!(
            "{:>6} ms  cancelled: another copy took the clipboard",
            state.start.elapsed().as_millis()
        );
    }

    /// Who holds the other end of the pipe `fd` (its read end): the
    /// process that asked for the data.
    fn reader_of(fd: &std::os::fd::OwnedFd) -> String {
        let ours = std::fs::read_link(format!("/proc/self/fd/{}", fd.as_raw_fd()))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let me = std::process::id().to_string();
        let mut who = Vec::new();
        for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
            let pid = entry.file_name().to_string_lossy().into_owned();
            if pid == me || !pid.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let fds = entry.path().join("fd");
            let holds = std::fs::read_dir(&fds).into_iter().flatten().flatten().any(|f| {
                std::fs::read_link(f.path()).is_ok_and(|p| p.to_string_lossy() == ours)
            });
            if holds {
                let cmd = std::fs::read_to_string(entry.path().join("cmdline"))
                    .unwrap_or_default()
                    .replace('\0', " ");
                who.push(format!("{pid} {}", cmd.trim()));
            }
        }
        if who.is_empty() { "?".into() } else { who.join(" | ") }
    }

    impl Dispatch<ZwlrDataControlSourceV1, ()> for State {
        fn event(
            state: &mut Self,
            _: &ZwlrDataControlSourceV1,
            event: zwlr_data_control_source_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                zwlr_data_control_source_v1::Event::Send { mime_type, fd } => {
                    let who = reader_of(&fd);
                    println!(
                        "{:>6} ms  asked for {mime_type:?} by {who}",
                        state.start.elapsed().as_millis()
                    );
                    let mut file = std::fs::File::from(fd);
                    let body: &[u8] = if mime_type == "x-kde-passwordManagerHint" {
                        b"secret"
                    } else {
                        TEXT.as_bytes()
                    };
                    let _ = file.write_all(body);
                }
                zwlr_data_control_source_v1::Event::Cancelled => state.cancelled = true,
                _ => {}
            }
        }
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(
            state: &mut Self,
            registry: &wl_registry::WlRegistry,
            event: wl_registry::Event,
            _: &(),
            _: &Connection,
            handle: &QueueHandle<Self>,
        ) {
            if let wl_registry::Event::Global { name, interface, version } = event {
                match interface.as_str() {
                    "wl_seat" if state.seat.is_none() => {
                        state.seat = Some(registry.bind(name, version.min(7), handle, ()));
                    }
                    "zwlr_data_control_manager_v1" => {
                        state.manager = Some(registry.bind(name, version.min(2), handle, ()));
                    }
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<WlSeat, ()> for State {
        fn event(_: &mut Self, _: &WlSeat, _: wayland_client::protocol::wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<ZwlrDataControlManagerV1, ()> for State {
        fn event(_: &mut Self, _: &ZwlrDataControlManagerV1, _: wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
    impl Dispatch<ZwlrDataControlDeviceV1, ()> for State {
        fn event(_: &mut Self, _: &ZwlrDataControlDeviceV1, _: zwlr_data_control_device_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
        wayland_client::event_created_child!(State, ZwlrDataControlDeviceV1, [
            zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1, ()),
        ]);
    }
    impl Dispatch<wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1, ()> for State {
        fn event(_: &mut Self, _: &wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1, _: wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }
}
