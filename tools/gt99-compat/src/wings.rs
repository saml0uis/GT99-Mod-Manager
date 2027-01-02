//! The last, reversible layer of the reviewed 0.9.3 image.
//! Rims and Events still validate their own *complete* underlying image.
//! With Rims present the two modules share the existing RX and RW pages.
//! No executable bytes, paths or patch addresses are taken from a descriptor.
use super::*;
include!("wing-profile.in");
const CODE:&[u8]=include!("wing-glue.in");
const AT:usize=0x37e3000;
const START:usize=0x1a00;
const ADD:usize=0x600;
const MAGIC:&[u8]=b".wing093";
const JOINT:&[u8]=b".wrim093";
pub fn approved()->&'static str{APPROVED}
pub fn size()->i64{SIZE}
fn path(root:&Path)->PathBuf{root.join("GT99Manager/Wings.dll")}
fn n(b:&[u8],p:usize)->usize{u32::from_le_bytes(b[p..p+4].try_into().unwrap())as usize}
fn set(b:&mut[u8],p:usize,x:usize){b[p..p+4].copy_from_slice(&(x as u32).to_le_bytes())}
fn head(i:usize)->usize{0x188+40*i}
fn expect(ok:bool)->Result<()>{if !ok{return Err("Wings profile mismatch. Preserve the installation and restore the matching package.".into())}Ok(())}
fn tag(b:&[u8])->Option<(usize,bool)>{
    if b.len()<0x3670000 || b.get(0..2)!=Some(b"MZ"){return None}
    for j in 9..=13{
        let s=&b[head(j)..head(j)+8];
        if s==MAGIC||s==JOINT{return Some((j,s==JOINT))}
    }
    None
}
pub fn active(root:&Path)->Result<bool>{
    let p=root.join("game.exe");guard(&p)?;
    let mut header=[0u8;1024];fs::File::open(&p)?.read_exact(&mut header)?;
    Ok((9..=13).any(|j|{let s=&header[head(j)..head(j)+8];s==MAGIC||s==JOINT}))
}
fn hooks(b:&mut[u8],add:bool)->Result<()> {
    for &(rva,entry,old) in SITES {
        let mut new=vec![0x90;old.len()];
        new[0]=0xe8;
        let relative=(AT+START+entry)as i32-(rva+5)as i32;
        new[1..5].copy_from_slice(&relative.to_le_bytes());
        let site=&mut b[rva-0xc00..rva-0xc00+old.len()];
        expect(site==if add{old}else{&new})?;
        site.copy_from_slice(if add{&new}else{old});
    }
    Ok(())
}
fn compose(mut b:Vec<u8>)->Result<Vec<u8>>{
    expect(b.len()>=57_074_688 && b.len()<240<<20 && CODE.len()<=ADD && tag(&b).is_none())?;
    hooks(&mut b,true)?;
    let count=b[0x86]as usize;
    let extra;
    if matches!(count,13|15){
        let a=head(count-3);let d=a+40;let t=d+40;
        let offset=n(&b,d+20);
        expect(&b[a..a+8]==b".wheel\0\0" && &b[d..d+8]==b".wview\0\0" && &b[t..t+8]==b".wlabels" &&
               n(&b,a+8)==0x19ac && n(&b,a+12)==AT && n(&b,a+16)==START && n(&b,a+20)+START==offset &&
               n(&b,d+8)==32 && n(&b,d+12)==AT+8192 && n(&b,d+16)==512 && offset+512==n(&b,t+20) && offset+512<b.len())?;
        expect(b[offset+32..offset+80].iter().all(|&x|x==0))?;
        b.splice(offset..offset,CODE.iter().copied().chain(std::iter::repeat_n(0,ADD-CODE.len())));
        b[a..a+8].copy_from_slice(JOINT);
        set(&mut b,a+8,START+CODE.len());set(&mut b,a+16,START+ADD);
        set(&mut b,d+8,80);set(&mut b,d+20,offset+ADD);set(&mut b,t+20,offset+ADD+512);
        extra=ADD;
    }else{
        expect(matches!(count,9|12)&&n(&b,0xd0)<=AT&&b[head(count)..head(count+3)].iter().all(|&x|x==0))?;
        let old=n(&b,0xd0);let check=n(&b,0xd8);
        let mut i=count;
        if old<AT{
            let h=head(i);b[h..h+6].copy_from_slice(b".wgpad");set(&mut b,h+8,AT-old);
            set(&mut b,h+12,old);set(&mut b,h+36,0x42000080);i+=1;
        }
        let off=b.len();
        for (j,name,addr,size,raw,pos,flags) in [(i,MAGIC,AT,START+CODE.len(),8192,off,0x60000020),
             (i+1,b".wgstate" as &[u8],AT+8192,80,512,off+8192,0xc0000040)]{
            let h=head(j);b[h..h+8].copy_from_slice(name);
            for (p,v)in [(8,size),(12,addr),(16,raw),(20,pos),(36,flags)]{set(&mut b,h+p,v)}
        }
        b[0x86]=(i+2)as u8;b.resize(off+8704,0);
        set(&mut b,off,old);set(&mut b,off+4,check);set(&mut b,off+8,count);
        b[off+START..off+START+CODE.len()].copy_from_slice(CODE);
        set(&mut b,0xd0,AT+12288);set(&mut b,0xd8,0);
        let total=n(&b,0xa0)+512;set(&mut b,0xa0,total);extra=8192;
    }
    let total=n(&b,0x9c)+extra;set(&mut b,0x9c,total);
    Ok(b)
}
fn split(b:&[u8])->Result<Option<Vec<u8>>>{
    let Some((i,paired))=tag(b)else{return Ok(None)};
    let h=head(i);let mut x=b.to_vec();let extra;
    if paired{
        expect(matches!(i,10|12))?;
        let p=n(b,h+20)+START;
        expect(p+ADD+512<b.len() && p>56_000_000)?;
        x.drain(p..p+ADD);x[h..h+8].copy_from_slice(b".wheel\0\0");
        set(&mut x,h+8,0x19ac);set(&mut x,h+16,START);
        set(&mut x,h+48,32);set(&mut x,h+60,p);set(&mut x,h+100,p+512);extra=ADD;
    }else{
        let p=b.len()-8704;
        let count=n(b,p+8);
        expect(matches!(count,9|12) && (i==count || i==count+1) && n(b,0xa0)>=512)?;
        set(&mut x,0xd0,n(b,p));set(&mut x,0xd8,n(b,p+4));
        set(&mut x,0xa0,n(b,0xa0)-512);x[0x86]=count as u8;
        x[head(count)..head(i+2)].fill(0);x.truncate(p);extra=8192;
    }
    expect(n(b,0x9c)>=extra)?;
    set(&mut x,0x9c,n(b,0x9c)-extra);hooks(&mut x,false)?;
    expect(compose(x.clone())?==b)?;
    Ok(Some(x))
}
pub fn base(root:&Path)->Result<Vec<u8>>{
    let data=read(&root.join("game.exe"),240<<20)?;
    Ok(split(&data)?.unwrap_or(data))
}
pub fn commit(root:&Path,old:&str,next:&[u8])->Result<()>{
    if !active(root)?{return transaction::publish(root,old,next)}
    let raw=read(&root.join("game.exe"),240<<20)?;
    expect(hex(&split(&raw)?.ok_or("Expected Wings")?)==old)?;
    verify(&path(root),RENDER)?;
    transaction::publish(root,&hex(&raw),&compose(next.to_vec())?)
}
pub fn change(root:&Path,on:bool)->Result<()>{
    let raw=read(&root.join("game.exe"),240<<20)?;
    let base=split(&raw)?;
    expect(base.is_some()!=on)?;
    let prior=base.as_deref().unwrap_or(&raw);
    let state=rims::info(root,prior)?;
    let digest=fingerprint_of(root,&state)?;
    let runtime=path(root);
    if on{
        expect(matches!(digest.as_str(),STOCK|compatibility::PATCHED))?;
        let pkg=read(&root.join("GT99Manager/packages").join(format!("{APPROVED}.gtmod")),rims::LIMIT)?;
        expect(hex(&pkg)==APPROVED)?;
        let dll=modfile::pack::reviewed_members(&pkg)?.remove("Wings.dll").ok_or("Missing renderer")?;
        expect(hex(&dll)==RENDER)?;
        let next=compose(raw.clone())?;
        expect(split(&next)?.as_deref()==Some(prior))?;
        if state["active"]==true||digest!=STOCK{verify(&rims::stock_path(root),STOCK)?}else{rims::ensure_stock(root,prior)?}
        let side=root.join("wings");guard(&side)?;fs::create_dir_all(side)?;
        guard(&runtime)?;let existed=runtime.try_exists()?;
        put(&runtime,&dll)?;
        if let Err(err)=transaction::publish(root,&hex(&raw),&next){
            if !existed && verify(&root.join("game.exe"),&hex(&raw)).is_ok() && verify(&runtime,RENDER).is_ok(){let _=fs::remove_file(&runtime);}
            return Err(err)
        }
    }else{
        transaction::publish(root,&hex(&raw),prior)?;
        if verify(&runtime,RENDER).is_ok(){let _=fs::remove_file(&runtime);}
    }
    Ok(())
}
