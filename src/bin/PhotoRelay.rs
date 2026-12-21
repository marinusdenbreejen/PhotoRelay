#![windows_subsystem = "windows"]
#[cfg(windows)]
#[link(name = "synchronization")]
extern "system" {}

#[cfg(any(windows, target_os = "macos"))]
mod app {
    use photorelay::*;
    use rustls::{ClientConfig, ClientConnection, StreamOwned};
    use serde_json::{json, Value};
    use std::{
        fs,
        io::{Cursor, Write},
        net::{TcpStream, ToSocketAddrs},
        path::{Path, PathBuf},
        process::Command,
        sync::{Arc, Mutex},
        thread,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    use tauri::{
        menu::{Menu, MenuItem},
        tray::TrayIconBuilder,
        Manager,
    };
    #[cfg(windows)]
    use winreg::{enums::*, RegKey};
    static STATE: Mutex<Value> = Mutex::new(Value::Null);

    #[cfg(windows)]
    #[tauri::command]
    fn pair(response:String)->bool{let _=response;false}
    #[tauri::command]
    fn open_update(){
        #[cfg(target_os="macos")]
        if Path::new("PhotoRelay.dmg").exists(){let _=Command::new("/usr/bin/open").arg("PhotoRelay.dmg").spawn();}
    }
    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
    fn save_config(s: &Value) -> Result<()> {
        let mut v = s.clone();
        for k in ["status", "update","mac","request"] {
            v.as_object_mut().unwrap().remove(k);
        }
        fs::write("settings.tmp", serde_json::to_vec_pretty(&v)?)?;
        fs::rename("settings.tmp", "settings.json")?;
        Ok(())
    }
    #[cfg(target_os="macos")]
    include!("../mac.rs");
    #[cfg(windows)]
    fn startup(enable: bool) -> Result<()> {
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")?;
        if enable {
            k.set_value(
                "PhotoRelay",
                &format!("\"{}\" --tray", std::env::current_exe()?.display()),
            )?;
        } else if let Err(e) = k.delete_value("PhotoRelay") {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.into());
            }
        }
        Ok(())
    }
    #[tauri::command]
    fn state() -> Value {
        STATE.lock().unwrap().clone()
    }
    #[tauri::command]
    fn configure(
        folder: String,
        clipboard: bool,
        cleanup: bool,
        days: u64,
        autostart: bool,
        notify: bool,
    ) -> std::result::Result<(), String> {
        let p = Path::new(&folder);
        if !p.is_absolute() || folder.starts_with("\\\\") || !(1..=3650).contains(&days) {
            return Err("Kies een lokale map en 1 tot 3650 dagen.".into());
        }
        fs::create_dir_all(p).map_err(|e| e.to_string())?;
        startup(autostart).map_err(|e| e.to_string())?;
        let mut s = STATE.lock().unwrap();
        let mut v = s.clone();
        v["folder"] = json!(folder);
        v["clipboard"] = json!(clipboard);
        v["cleanup"] = json!(cleanup);
        v["days"] = json!(days);
        v["autostart"] = json!(autostart);
        v["notify"] = json!(notify);
        save_config(&v).map_err(|e| e.to_string())?;
        *s = v;
        Ok(())
    }
    #[tauri::command]
    fn open_folder() {
        let s = state();
        if let Some(p) = s["folder"].as_str() {
            let _ = Command::new(if cfg!(windows){"explorer.exe"}else{"/usr/bin/open"}).arg(p).spawn();
        }
    }
    #[cfg(windows)]
    fn toast(msg: &str) -> windows::core::Result<()> {
        use windows::{
            core::HSTRING,
            Data::Xml::Dom::XmlDocument,
            UI::Notifications::{ToastNotification, ToastNotificationManager},
        };
        let xml = XmlDocument::new()?;
        let msg = msg
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        xml.LoadXml(&HSTRING::from(format!(r#"<toast><visual><binding template="ToastGeneric"><text>PhotoRelay</text><text>{msg}</text></binding></visual></toast>"#)))?;
        let id = HSTRING::from("nl.photorelay.desktop");
        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&id)?;
        notifier.Show(&ToastNotification::CreateToastNotification(&xml)?)
    }
    fn bell(msg: &str) {
        if state()["notify"] == true {
            let _ = toast(msg);
        }
    }
    fn store(data: &[u8]) -> Result<()> {
        let ext = extension(data)?;
        let mut reader = image::ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16000);
        limits.max_image_height = Some(16000);
        limits.max_alloc = Some(256_000_000);
        reader.limits(limits);
        let im = reader.decode()?;
        let settings = state();
        let folder = PathBuf::from(settings["folder"].as_str().ok_or("map")?);
        fs::create_dir_all(&folder)?;
        let name = format!("PhotoRelay-{}.{}", now(), ext);
        let file = folder.join(&name);
        let mut out = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)?;
        out.write_all(data)?;
        out.sync_all()?;
        drop(out);
        {
            let mut v = STATE.lock().unwrap();
            let list = v["files"].as_array_mut().ok_or("historie")?;
            list.insert(
                0,
                json!({"name":name,"at":now(),"path":file,"size":data.len(),"sha":hash(data)}),
            );
            if let Err(e) = save_config(&v) {
                eprintln!("{e}");
            }
        }
        let mut msg = format!("{} opgeslagen", name);
        if settings["clipboard"] == true {
            let rgba = im.into_rgba8();
            let result = arboard::Clipboard::new().and_then(|mut c| {
                c.set_image(arboard::ImageData {
                    width: rgba.width() as usize,
                    height: rgba.height() as usize,
                    bytes: rgba.as_raw().as_slice().into(),
                })
            });
            if result.is_err() {
                msg.push_str(" · klembord niet beschikbaar")
            }
        }
        bell(&msg);
        Ok(())
    }
    fn hash(data: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(data))
    }
    fn cleanup() {
        let mut s = STATE.lock().unwrap();
        if s["cleanup"] != true {
            return;
        }
        let cutoff = now().saturating_sub(s["days"].as_u64().unwrap_or(7) * 86400000);
        if let Some(files) = s["files"].as_array_mut() {
            files.retain(|f| {
                if f["at"].as_u64().unwrap_or(u64::MAX) > cutoff {
                    return true;
                }
                let Some(p) = f["path"].as_str().map(Path::new) else {
                    return true;
                };
                if !p.exists() {
                    return false;
                }
                if !p
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with("PhotoRelay-")
                {
                    return true;
                }
                if fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() <= MAX as u64)
                    && fs::read(p).is_ok_and(|b| f["sha"] == hash(&b))
                {
                    return fs::remove_file(p).is_err();
                }
                true
            });
            let _ = save_config(&s);
        }
    }
    fn listen() -> Result<()> {
        let host = fs::read_to_string("host.txt")?.trim().to_owned();
        let cfg = ClientConfig::builder()
            .with_root_certificates(roots()?)
            .with_client_auth_cert(vec![cert("device.der")?], key()?)?;
        let conn = ClientConnection::new(Arc::new(cfg), host.clone().try_into()?)?;
        let tcp = (host.as_str(), 49222)
            .to_socket_addrs()?
            .find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(4)).ok())
            .ok_or("offline")?;
        tcp.set_read_timeout(Some(Duration::from_secs(15)))?;
        tcp.set_write_timeout(Some(Duration::from_secs(8)))?;
        let mut io = StreamOwned::new(conn, tcp);
        loop {
            let data = receive(&mut io)?;
            STATE.lock().unwrap()["status"] = json!("Verbonden");
            let ok = data.is_empty() || store(&data).is_ok();
            io.write_all(&[u8::from(ok)])?;
            io.flush()?;
            if !ok {
                bell("Opslaan mislukt. Controleer de map en het bestandsformaat.")
            }
        }
    }
    fn show(app: &tauri::AppHandle) {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
    pub fn run() -> Result<()> {
        #[cfg(windows)]
        std::env::set_current_dir(std::env::current_exe()?.parent().unwrap())?;
        #[cfg(target_os="macos")]
        prepare_mac()?;
        let mut s: Value = if Path::new("settings.json").exists() {
            serde_json::from_slice(&fs::read("settings.json")?)?
        } else {
            let dir = directories::BaseDirs::new()
                .ok_or("home")?
                .home_dir()
                .join("Pictures")
                .join("PhotoRelay");
            fs::create_dir_all(&dir)?;
            let v = json!({"folder":dir,"clipboard":true,"autostart":startup(true).is_ok(),"cleanup":true,"days":7,"notify":true,"files":[]});
            save_config(&v)?;
            v
        };
        s["status"] = json!("Verbinden…");
        *STATE.lock().unwrap() = s;

        let builder=tauri::Builder::default();
        #[cfg(target_os="macos")]
        let builder=builder.plugin(tauri_plugin_notification::init());
        builder
            .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
            .invoke_handler(tauri::generate_handler![state, configure, open_folder, pair, open_update])
            .setup(|app| {
                #[cfg(target_os="macos")]
                {
                    app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                    let _=APP.set(app.handle().clone());
                    let mut v=STATE.lock().unwrap();
                    v["mac"]=json!(true);
                    v["request"]=json!(request().map_err(|e|std::io::Error::other(e.to_string()))?);
                }
                let open = MenuItem::with_id(app, "open", "PhotoRelay openen", true, None::<&str>)?;
                let folder = MenuItem::with_id(app, "folder", "Ontvangstmap", true, None::<&str>)?;
                let exit = MenuItem::with_id(app, "exit", "Afsluiten", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&open, &folder, &exit])?;
                TrayIconBuilder::new()
                    .icon(app.default_window_icon().unwrap().clone())
                    .tooltip("PhotoRelay")
                    .menu(&menu)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "open" => show(app),
                        "folder" => open_folder(),
                        "exit" => app.exit(0),
                        _ => {}
                    })
                    .build(app)?;
                if !Path::new("device.der").exists() || !std::env::args().any(|a| a == "--tray") {
                    show(app.handle());
                }
                thread::spawn(|| loop {
                    if !Path::new("device.der").exists(){
                        STATE.lock().unwrap()["status"]=json!("Nog niet gekoppeld");
                        thread::sleep(Duration::from_secs(2));continue
                    }
                    let _ = listen();
                    STATE.lock().unwrap()["status"] = json!("Pi niet bereikbaar");
                    thread::sleep(Duration::from_secs(3));
                });
                thread::spawn(|| loop {
                    let msg = match update() {
                        Ok(true) if cfg!(target_os="macos") => "Update beschikbaar",
                        Ok(true) => "Update klaar · herstart PhotoRelay",
                        Ok(false) => "Actueel",
                        Err(_) => "Updatecontrole mislukt",
                    };
                    STATE.lock().unwrap()["update"] = json!(msg);
                    thread::sleep(Duration::from_secs(86400));
                });
                thread::spawn(|| loop {
                    cleanup();
                    thread::sleep(Duration::from_secs(3600));
                });
                Ok(())
            })
            .on_window_event(|w, e| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                    api.prevent_close();
                    let _ = w.hide();
                }
            })
            .run(tauri::generate_context!())?;
        Ok(())
    }
}
#[cfg(any(windows, target_os = "macos"))]
fn main() {
    if let Err(e) = app::run() {
        let _ = std::fs::write("startup-error.txt", e.to_string());
    }
}
#[cfg(not(any(windows,target_os="macos")))]
fn main() {}
