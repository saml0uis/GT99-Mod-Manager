//! One Cosmetics adapter owns the last, reversible layer of the reviewed 0.9.3 image.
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
include!("lower-profile.in");

// Only the reviewed provider table selects code. The ZIP manifest may supply
// instructions for a person, never paths, loader names or program bytes.
pub struct Provider {
    pub bit:u8, pub recipe:&'static str, pub id:&'static str, pub capability:&'static str,
    pub descriptor:&'static [u8], pub package:&'static str, pub render:&'static str,
    pub module:&'static str, pub side:&'static str, pub bytes:i64,
    // Retired files can prove an installed state but cannot authorize an install.
    pub retired:&'static [(&'static str,&'static str)],
}
pub const PROVIDERS:&[Provider]=&[
    Provider{bit:1, recipe:"rear-wing-shop/1",id:"gt99.manager.wings",capability:"gtauto.wings/1",
       descriptor:include_bytes!("recovery-wings.json"),package:APPROVED,render:RENDER,
       module:"Wings.dll",side:"wings",bytes:SIZE,retired:&[]},
    Provider{bit:2, recipe:"lower-aero-shop/1",id:"gt99.manager.diffusers",capability:"gtauto.lower/1",
       descriptor:include_bytes!("recovery-lower.json"),package:LOWER_PACKAGE,render:LOWER_RENDER,
       module:"Lower.dll",side:"lower",bytes:LOWER_SIZE,
       retired:&[("e2a9a86ced9a448874856ef54bcbd6e869ce0a31b955c9c1e27a7c3b983e96dd",
                     "ac790f6bb23b597c78f5e8352c3531505590d6a4c18e18552bbf51a30a6055ef"),
                    ("40e69cfd922db6ac1f9a54887f2c5ba12414aa7eb2766422f05a523e938294ff",
                     "d359a8bcd16e22f3c222707f0d967b33d10db77720e41479bb7326d220a6376d")]},
];
pub fn provider(recipe:&str)->Option<&'static Provider>{PROVIDERS.iter().find(|p|p.recipe==recipe)}
pub fn size(mask:u8)->i64{PROVIDERS.iter().filter(|p|mask&p.bit!=0).map(|p|p.bytes).sum()}
fn path(root:&Path,p:&Provider)->PathBuf{root.join("GT99Manager").join(p.module)}
// Keep the public RC1 loader and every original hook. Only its two final
// fixed-width string literals differ for the two new compositions.
fn code(mask:u8)->Result<Vec<u8>> {
    let tail:&[u8]=match mask {
        1=>b"gt99_wing_observe\0\\GT99Manager\\Wings.dll\0",
        2=>b"gt99_aero_observe\0\\GT99Manager\\Lower.dll\0",
        3=>b"gt99_both_observe\0\\GT99Manager\\Lower.dll\0",
        _=>return Err("Unsupported Cosmetics selection".into()),
    };
    let prefix=CODE.strip_suffix(b"gt99_wing_observe\0\\GT99Manager\\Wings.dll\0").ok_or("Unknown adapter")?;
    expect(prefix.len()+tail.len()==CODE.len())?;
    Ok([prefix,tail].concat())
}
fn identify_code(buf:&[u8])->Result<u8>{
    for n in 1..=3{if buf==code(n)?{return Ok(n)}}
    Err("Unknown Cosmetics adapter. Preserve this installation.".into())
}
fn n(b:&[u8],p:usize)->usize{u32::from_le_bytes(b[p..p+4].try_into().unwrap())as usize}
fn set(b:&mut[u8],p:usize,x:usize){b[p..p+4].copy_from_slice(&(x as u32).to_le_bytes())}
fn head(i:usize)->usize{0x188+40*i}
fn expect(ok:bool)->Result<()>{if !ok{return Err("Cosmetics profile mismatch. Preserve the installation and restore the matching package.".into())}Ok(())}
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
fn compose(mut b:Vec<u8>,mask:u8)->Result<Vec<u8>>{
    let loader=code(mask)?;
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
        b.splice(offset..offset,loader.iter().copied().chain(std::iter::repeat_n(0,ADD-CODE.len())));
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
        b[off+START..off+START+CODE.len()].copy_from_slice(&loader);
        set(&mut b,0xd0,AT+12288);set(&mut b,0xd8,0);
        let total=n(&b,0xa0)+512;set(&mut b,0xa0,total);extra=8192;
    }
    let total=n(&b,0x9c)+extra;set(&mut b,0x9c,total);
    Ok(b)
}
fn split(b:&[u8])->Result<Option<(Vec<u8>,u8)>>{
    let Some((i,paired))=tag(b)else{return Ok(None)};
    let h=head(i);let mut x=b.to_vec();let extra;
    let off=n(b,h+20)+START;
    let mask=identify_code(b.get(off..off+CODE.len()).ok_or("Invalid module offset")?)?;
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
    expect(compose(x.clone(),mask)?==b)?;
    Ok(Some((x,mask)))
}
pub fn selection(root:&Path)->Result<u8>{
    use std::io::{Seek,SeekFrom};
    if !active(root)?{return Ok(0)}
    let file=root.join("game.exe");
    guard(&file)?;
    let mut f=fs::File::open(file)?;
    let mut header=[0u8;1024]; f.read_exact(&mut header)?;
    let h=(9..=13).map(head).find(|&j|{
        let s=&header[j..j+8];s==MAGIC||s==JOINT
    }).ok_or("Cosmetics changed")?;
    f.seek(SeekFrom::Start((n(&header,h+20)+START)as u64))?;
    let mut buf=vec![0;CODE.len()];
    f.read_exact(&mut buf)?;
    identify_code(&buf)
}
pub fn base(root:&Path)->Result<Vec<u8>>{
    let data=read(&root.join("game.exe"),240<<20)?;
    Ok(split(&data)?.map(|v|v.0).unwrap_or(data))
}
pub fn previous(root:&Path,p:&Provider)->Result<Option<&'static str>>{
    let sha=hex(&read(&path(root,p),rims::LIMIT)?);
    if sha==p.render{return Ok(None)}
    let old=p.retired.iter().find(|(_,old)|*old==sha).map(|pair|pair.1);
    expect(old.is_some())?;
    Ok(old)
}
pub fn stale(root:&Path,p:&Provider)->Result<bool>{
    Ok(previous(root,p)?.is_some())
}
fn verify_modules(root:&Path,mask:u8)->Result<()>{
    for p in PROVIDERS.iter().filter(|p|p.bit&mask!=0){stale(root,p)?;}
    Ok(())
}
fn payload(root:&Path,p:&Provider)->Result<Vec<u8>>{
    let pkg=read(&root.join("GT99Manager/packages").join(format!("{}.gtmod",p.package)),rims::LIMIT)?;
    expect(hex(&pkg)==p.package)?;
    let dll=modfile::pack::reviewed_members(&pkg)?.remove(p.module).ok_or("Missing renderer")?;
    expect(hex(&dll)==p.render && dll.len() as i64==p.bytes)?;
    Ok(dll)
}
// Called under the normal transaction lock. The loader ABI is unchanged.
// Verify both revisions before the one same-directory atomic publication.
pub fn refresh(root:&Path,p:&Provider)->Result<()>{
    let game=root.join("game.exe");
    let raw=read(&game,240<<20)?;
    let (_,mask)=split(&raw)?.ok_or("Missing provider")?;
    verify_modules(root,mask)?;
    expect(mask&p.bit!=0 && stale(root,p)?)?;
    let dst=path(root,p);
    let tmp=dst.with_extension(format!("{}.update",std::process::id()));
    absent(&tmp)?;
    put(&tmp,&payload(root,p)?)?;
    let result=(||->Result<()>{
        verify(&tmp,p.render)?;
        verify(&game,&hex(&raw))?;
        expect(stale(root,p)?)?;
        fs::rename(&tmp,&dst)?;
        Ok(())
    })();
    if result.is_err() && verify(&tmp,p.render).is_ok(){let _=fs::remove_file(&tmp);}
    result
}
pub fn commit(root:&Path,old:&str,next:&[u8])->Result<()>{
    if !active(root)?{return transaction::publish(root,old,next)}
    let raw=read(&root.join("game.exe"),240<<20)?;
    let (base,mask)=split(&raw)?.ok_or("Expected Cosmetics")?;
    expect(hex(&base)==old)?;
    verify_modules(root,mask)?;
    transaction::publish(root,&hex(&raw),&compose(next.to_vec(),mask)?)
}
pub fn change(root:&Path,recipe:Option<&str>,on:bool)->Result<()>{
    let raw=read(&root.join("game.exe"),240<<20)?;
    let (base,was)=split(&raw)?.unwrap_or_else(||(raw.clone(),0));
    let next=match recipe{
        Some(k)=>{
            let bit=provider(k).ok_or("Unknown provider")?.bit;
            if on {was|bit} else {was&!bit}
        }
        None if !on=>0,
        _=>return Err("Missing selection".into())
    };
    expect(was!=next)?;
    verify_modules(root,was)?;
    let state=rims::info(root,&base)?;
    let digest=fingerprint_of(root,&state)?;
    let image=if next==0{base.clone()}else{
        expect(matches!(digest.as_str(),STOCK|compatibility::PATCHED))?;
        let data=compose(base.clone(),next)?;
        expect(split(&data)?==Some((base.clone(),next)))?;
        data
    };
    if on {
        let p=provider(recipe.unwrap()).ok_or("Missing provider")?;
        let dll=payload(root,p)?;
        if state["active"]==true||digest!=STOCK{verify(&rims::stock_path(root),STOCK)?}else{rims::ensure_stock(root,&base)?}
        let side=root.join(p.side);guard(&side)?;fs::create_dir_all(side)?;
        let runtime=path(root,p);
        guard(&runtime)?;let existed=runtime.try_exists()?;
        put(&runtime,&dll)?;
        if let Err(err)=verify_modules(root,next).and_then(|_|transaction::publish(root,&hex(&raw),&image)){
            if !existed && verify(&root.join("game.exe"),&hex(&raw)).is_ok() && verify(&runtime,p.render).is_ok(){let _=fs::remove_file(&runtime);}
            return Err(err)
        }
    }else{
        transaction::publish(root,&hex(&raw),&image)?;
        for p in PROVIDERS.iter().filter(|p|was&p.bit!=0 && next&p.bit==0){
            let runtime=path(root,p);
            if stale(root,p).is_ok(){let _=fs::remove_file(&runtime);}
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn reversible_selection(){
        assert_eq!(code(1).unwrap(),CODE);
        for i in 1..=3 {assert_eq!(identify_code(&code(i).unwrap()).unwrap(),i)}
        let mut unknown=CODE.to_vec();unknown[0]^=1;
        assert!(identify_code(&unknown).is_err());
        assert!(code(0).is_err());
    }
}
