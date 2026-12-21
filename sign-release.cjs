const fs=require("fs"),crypto=require("crypto"),dir=process.argv[2],tag=process.argv[3];
const priv=fs.readFileSync(process.argv[4]);
const pub=fs.readFileSync("release.pem.txt");
for(const file of process.argv.length>5 ? process.argv.slice(5) : ["PhotoRelay.exe","relay","PhotoRelay.dmg"]){
 const data=fs.readFileSync(dir+"/"+file);
 const msg=Buffer.concat([Buffer.from(tag+"/"+file+"\n"),data]);
 const sig=crypto.sign(null,msg,priv);
 if(!crypto.verify(null,msg,pub,sig))throw Error("Foute sleutel");
 msg[0]^=1;if(crypto.verify(null,msg,pub,sig))throw Error("Controle mislukt");
 fs.writeFileSync(dir+"/"+file+".sig",sig);
 console.log(file,crypto.createHash("sha256").update(data).digest("hex"))
}

