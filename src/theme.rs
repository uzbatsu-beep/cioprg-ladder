//! UI appearance is independent of the offline ladder semantics.
//! Win32 COLORREF values (0x00BBGGRR), never RGB literals in paint code.
use std::{fs, io::{self, Write}, path::Path, sync::atomic::{AtomicU64, Ordering}};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { Light, Dark, System }
impl Mode {
    pub const ALL: [Self;3] = [Self::Light,Self::Dark,Self::System];
    pub const fn name(self)->&'static str { match self {Self::Light=>"Light",Self::Dark=>"Dark",Self::System=>"System"} }
    pub const fn dark(self, system_dark:bool)->bool { match self {Self::Light=>false,Self::Dark=>true,Self::System=>system_dark} }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette { Blue,Cyan,Teal,Amber,Violet,Neutral }
impl Palette {
    pub const ALL:[Self;6]=[Self::Blue,Self::Cyan,Self::Teal,Self::Amber,Self::Violet,Self::Neutral];
    pub const fn name(self)->&'static str {match self{Self::Blue=>"Blue",Self::Cyan=>"Cyan",Self::Teal=>"Teal",Self::Amber=>"Amber",Self::Violet=>"Violet",Self::Neutral=>"Neutral"}}
    const fn accent(self,dark:bool)->u32 {
        rgb(match (self,dark) {
            (Self::Blue,false)=>0x2463c7,(Self::Blue,true)=>0x66aaff,
            (Self::Cyan,false)=>0x08758e,(Self::Cyan,true)=>0x49c5e6,
            (Self::Teal,false)=>0x08776e,(Self::Teal,true)=>0x44c5ba,
            (Self::Amber,false)=>0x92570b,(Self::Amber,true)=>0xedb85a,
            (Self::Violet,false)=>0x7440bc,(Self::Violet,true)=>0xbba0fa,
            (Self::Neutral,false)=>0x515f71,(Self::Neutral,true)=>0xb4becb,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {pub mode:Mode,pub palette:Palette}
impl Settings {
    pub const DEFAULT:Self=Self{mode:Mode::Light,palette:Palette::Blue};
    pub fn parse(text:&str)->io::Result<Self>{
        let mut mode=None;let mut palette=None;
        for line in text.lines(){
            let line=line.trim();
            if line.is_empty()||line.starts_with('#'){continue;}
            let Some((key,value))=line.split_once('=') else{return Err(bad_settings())};
            match key{
                "theme" if mode.is_none()=>mode=Some(Mode::ALL.into_iter().find(|m|m.name()==value).ok_or_else(bad_settings)?),
                "palette" if palette.is_none()=>palette=Some(Palette::ALL.into_iter().find(|p|p.name()==value).ok_or_else(bad_settings)?),
                _=>return Err(bad_settings()),
            }
        }
        Ok(Self{mode:mode.ok_or_else(bad_settings)?,palette:palette.ok_or_else(bad_settings)?})
    }
    pub fn load(path:&Path)->io::Result<Self>{
        match fs::read_to_string(path){
            Ok(s)=>Self::parse(&s),
            Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(Self::DEFAULT),
            Err(e)=>Err(e),
        }
    }
    pub fn save(self,path:&Path)->io::Result<()>{
        if let Some(dir)=path.parent().filter(|p|!p.as_os_str().is_empty()){fs::create_dir_all(dir)?;}
        static NEXT:AtomicU64=AtomicU64::new(0);
        let (temp,mut file)=loop{
            let mut name=path.as_os_str().to_os_string();
            name.push(format!(".tmp-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            let p=std::path::PathBuf::from(name);
            match fs::OpenOptions::new().write(true).create_new(true).open(&p){
                Ok(f)=>break(p,f),
                Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
                Err(e)=>return Err(e),
            }
        };
        let result=write!(file,"# cioprg-ladder appearance v1\ntheme={}\npalette={}\n",self.mode.name(),self.palette.name()).and_then(|_|file.sync_all());
        drop(file);
        let result=result.and_then(|_|fs::rename(&temp,path));
        if result.is_err(){let _=fs::remove_file(temp);}
        result
    }
}
fn bad_settings()->io::Error{io::Error::new(io::ErrorKind::InvalidData,"Некорректные настройки оформления")}
pub const fn rgb(c:u32)->u32{((c&0xff)<<16)|(c&0xff00)|((c>>16)&0xff)}
const fn mix(a:u32,b:u32,p:u32)->u32{
    let r=((a&255)*(100-p)+(b&255)*p)/100;
    let g=(((a>>8)&255)*(100-p)+((b>>8)&255)*p)/100;
    let b=(((a>>16)&255)*(100-p)+((b>>16)&255)*p)/100;
    r|(g<<8)|(b<<16)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Colors{
    pub dark:bool,pub bg:u32,pub panel:u32,pub canvas:u32,pub header:u32,pub line:u32,
    pub text:u32,pub dim:u32,pub accent:u32,pub selection:u32,pub hover:u32,pub pressed:u32,
    pub wire:u32,pub nc:u32,pub block:u32,
}
impl Colors{
    pub const fn new(dark:bool,palette:Palette)->Self{
        let (bg,panel,canvas,header,line,text,dim)=if dark{
            (0x191c21,0x20242b,0x171a1f,0x272c34,0x414a58,0xe2e7ef,0xa3afbf)
        }else{
            (0xeef1f5,0xffffff,0xfafbfc,0xf4f6f8,0xced5df,0x202936,0x5d6a7b)
        };
        let panel=rgb(panel);let accent=palette.accent(dark);
        Self{dark,bg:rgb(bg),panel,canvas:rgb(canvas),header:rgb(header),line:rgb(line),
            text:rgb(text),dim:rgb(dim),accent,
            selection:mix(panel,accent,if dark{22}else{12}),
            hover:mix(panel,accent,if dark{14}else{7}),pressed:mix(panel,accent,if dark{30}else{20}),
            wire:rgb(text),nc:rgb(text),block:accent}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn luminance(c:u32)->f64{
        let f=|n:u32|{let s=n as f64/255.0;if s<=0.04045{s/12.92}else{((s+0.055)/1.055).powf(2.4)}};
        0.2126*f(c&255)+0.7152*f((c>>8)&255)+0.0722*f((c>>16)&255)
    }
    fn contrast(a:u32,b:u32)->f64{let(a,b)=(luminance(a),luminance(b));(a.max(b)+0.05)/(a.min(b)+0.05)}
    #[test]
    fn all_palettes_keep_text_and_accent_legible(){
        for dark in [false,true]{
            for palette in Palette::ALL{
                let c=Colors::new(dark,palette);
                for bg in [c.panel,c.canvas,c.header,c.selection,c.hover,c.pressed]{
                    assert!(contrast(c.text,bg)>=4.5,"{palette:?} dark={dark} text");
                }
                for bg in [c.panel,c.canvas,c.header]{
                    assert!(contrast(c.accent,bg)>=4.5,"{palette:?} dark={dark} accent");
                    assert!(contrast(c.dim,bg)>=4.5,"{palette:?} dark={dark} dim");
                }
                assert_eq!(c.wire,c.nc); // NC differs by symbol, not diagnostic colour.
            }
        }
    }
    #[test]
    fn theme_and_palette_are_independent(){
        assert_eq!(rgb(0x123456),0x563412);
        assert!(Mode::System.dark(true));assert!(!Mode::System.dark(false));
        assert!(!Mode::Light.dark(true));assert!(Mode::Dark.dark(false));
        let a=Colors::new(false,Palette::Blue);let b=Colors::new(false,Palette::Teal);
        assert_eq!(a.canvas,b.canvas);assert_eq!(a.wire,b.wire);assert_ne!(a.accent,b.accent);
    }
    #[test]
    fn settings_roundtrip_and_invalid_input(){
        for mode in Mode::ALL{for palette in Palette::ALL{
            let s=Settings{mode,palette};
            assert_eq!(Settings::parse(&format!("theme={}\npalette={}\n",mode.name(),palette.name())).unwrap(),s);
        }}
        for s in ["","theme=bad\npalette=Blue","theme=Dark\npalette=bad","theme=Dark\ntheme=Light\npalette=Blue"]{
            assert!(Settings::parse(s).is_err());
        }
    }
    #[test]
    fn settings_save_replaces_previous_file(){
        static NEXT:AtomicU64=AtomicU64::new(0);
        let dir=loop{
            let p=std::env::temp_dir().join(format!("cioprg-theme-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
            match fs::create_dir(&p){Ok(())=>break p,Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("{e}")}
        };
        let p=dir.join("appearance.conf");
        assert_eq!(Settings::load(&p).unwrap(),Settings::DEFAULT);
        Settings{mode:Mode::Dark,palette:Palette::Amber}.save(&p).unwrap();
        let s=Settings{mode:Mode::System,palette:Palette::Teal};
        s.save(&p).unwrap();assert_eq!(Settings::load(&p).unwrap(),s);
        fs::remove_dir_all(dir).unwrap();
    }
}
