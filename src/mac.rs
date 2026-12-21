static APP:std::sync::OnceLock<tauri::AppHandle>=std::sync::OnceLock::new();
fn toast(msg:&str)->Result<()> {
    use tauri_plugin_notification::NotificationExt;
    APP.get().ok_or("app")?.notification().builder().title("PhotoRelay").body(msg).show()?;
    Ok(())
}
fn startup(enable:bool)->Result<()>{
    let dir=directories::BaseDirs::new().ok_or("home")?.home_dir().join("Library/LaunchAgents");
    let path=dir.join("nl.photorelay.desktop.plist");
    if enable{
        let exe=std::env::current_exe()?;
        if exe.starts_with("/Volumes")||exe.to_string_lossy().contains("/AppTranslocation/"){return Err("Sleep PhotoRelay eerst naar Apps.".into())}
        fs::create_dir_all(dir)?;
        let data=json!({"Label":"nl.photorelay.desktop","RunAtLoad":true,"ProgramArguments":[exe,"--tray"]});
        let tmp=path.with_extension("tmp");
        plist::to_file_xml(&tmp,&data)?;
        fs::rename(tmp,path)?;
    }else if path.exists(){fs::remove_file(path)?;}
    Ok(())
}
fn prepare_mac()->Result<()>{
    use std::os::unix::fs::PermissionsExt;
    let dir=directories::BaseDirs::new().ok_or("home")?.home_dir().join("Library/Application Support/PhotoRelay");
    fs::create_dir_all(&dir)?;
    fs::set_permissions(&dir,fs::Permissions::from_mode(0o700))?;
    std::env::set_current_dir(dir)?;
    fs::write("host.txt","pi.local")?;
    Ok(())
}
fn request()->Result<String>{
    use base64::{Engine,engine::general_purpose::STANDARD};
    use rcgen::{CertificateParams,KeyPair,DnType};
    use std::os::unix::fs::OpenOptionsExt;
    if Path::new("device.der").exists(){return Ok(String::new())}
    if !Path::new("device.key").exists(){
        let key=KeyPair::generate()?;
        fs::OpenOptions::new().create_new(true).write(true).mode(0o600).open("device.key")?.write_all(&key.serialize_der())?;
    }
    let kp=KeyPair::try_from(fs::read("device.key")?.as_slice())?;
    let mut params=CertificateParams::new(Vec::<String>::new())?;
    params.distinguished_name.push(DnType::CommonName,"PhotoRelay-Mac");
    let csr=params.serialize_request(&kp)?;
    Ok(format!("PR1.{}",STANDARD.encode(csr.der().as_ref())))
}
fn accept(response:&str)->Result<()>{
    use base64::{Engine,engine::general_purpose::STANDARD};
    if response.len()>8192||Path::new("device.der").exists(){return Err("Ongeldige aanvraag".into())}
    let (leaf,ca)=response.trim().strip_prefix("PR2.").and_then(|r|r.split_once('.')).ok_or("Plak het volledige antwoord dat begint met PR2.")?;
    let (leaf,ca)=(STANDARD.decode(leaf)?,STANDARD.decode(ca)?);
    let mut store=rustls::RootCertStore::empty();
    store.add(ca.clone().into())?;
    ClientConfig::builder().with_root_certificates(store).with_client_auth_cert(vec![leaf.clone().into()],key()?)?;
    fs::write("ca.der",ca)?;
    fs::write("device.tmp",leaf)?;
    fs::rename("device.tmp","device.der")?;
    Ok(())
}
#[tauri::command]
fn pair(response:String)->std::result::Result<bool,String>{
    let mut s=STATE.lock().unwrap();
    accept(&response).map_err(|e|e.to_string())?;
    s["request"]=json!("");
    Ok(true)
}
#[cfg(test)]
mod mac_tests {
    use super::*;
    #[test]
    fn first_launch(){
        let tmp=std::env::temp_dir().join(format!("pr-{}",std::process::id()));
        fs::create_dir(&tmp).unwrap();std::env::set_current_dir(&tmp).unwrap();
        assert!(request().unwrap().starts_with("PR1."));
        let k=fs::read("device.key").unwrap();
        request().unwrap();assert_eq!(k,fs::read("device.key").unwrap());
        assert!(accept("PR2.YWJj.YWJj").is_err());
        assert!(!Path::new("device.der").exists());
        test_transfer();
    }

    fn test_transfer(){
        use rcgen::{CertificateParams, KeyPair, IsCa, BasicConstraints, DnType};
        use base64::{Engine, engine::general_purpose::STANDARD};
        use rustls::{ServerConfig,ServerConnection,StreamOwned,server::WebPkiClientVerifier};
        use std::{net::TcpListener,io::Read};

        let authority=KeyPair::generate().unwrap();
        let mut params=CertificateParams::default();
        params.is_ca=IsCa::Ca(BasicConstraints::Unconstrained);
        params.distinguished_name.push(DnType::CommonName,"Test CA");
        let ca=params.self_signed(&authority).unwrap();
        let mac=KeyPair::try_from(fs::read("device.key").unwrap().as_slice()).unwrap();
        let leaf=CertificateParams::default().signed_by(&mac,&ca,&authority).unwrap();
        let response=format!("PR2.{}.{}", STANDARD.encode(leaf.der().as_ref()),STANDARD.encode(ca.der().as_ref()));
        accept(&response).unwrap();
        assert!(request().unwrap().is_empty());
        assert!(accept(&response).is_err());
        fs::write("host.txt","127.0.0.1").unwrap();
        let srv=KeyPair::generate().unwrap();
        let tls=CertificateParams::new(vec!["127.0.0.1".to_string()]).unwrap()
            .signed_by(&srv,&ca,&authority).unwrap();
        let verifier=WebPkiClientVerifier::builder(Arc::new(roots().unwrap())).build().unwrap();
        let cfg=ServerConfig::builder().with_client_cert_verifier(verifier).with_single_cert(
            vec![tls.der().clone()],rustls::pki_types::PrivatePkcs8KeyDer::from(srv.serialize_der()).into()).unwrap();
        let listener=TcpListener::bind("127.0.0.1:49222").unwrap();
        let png=include_bytes!("../icons/icon.png");
        let server=thread::spawn(move||{
            let (sock,_)=listener.accept().unwrap();
            sock.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
            let mut socket=StreamOwned::new(ServerConnection::new(Arc::new(cfg)).unwrap(),sock);
            let mut ack=[0];
            for payload in [&[][..],png.as_slice()]{
                send(&mut socket,payload).unwrap();
                socket.read_exact(&mut ack).unwrap();
                assert_eq!(ack,[1]);
            }
        });
        *STATE.lock().unwrap()=json!({"folder":"received","files":[],"clipboard":false,"notify":false});
        let _=listen();
        server.join().unwrap();
        let state=state();
        let path=state["files"][0]["path"].as_str().unwrap();
        assert_eq!(fs::read(path).unwrap(),png);
        assert_eq!(state["status"],"Verbonden");
    }
}
