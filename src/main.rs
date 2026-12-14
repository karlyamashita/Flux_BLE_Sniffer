#![no_std]
#![no_main]
use core::{arch::{asm,global_asm}, ptr::{read_volatile,write_volatile}, panic::PanicInfo};
global_asm!(r#"
.syntax unified
.thumb
.section .vectors,"a",%progbits
.word 0x20040000
.word reset_handler
.rept 15
.word fault
.endr
.word radio_irq
.rept 46
.word fault
.endr
.text
.global reset_handler
.thumb_func
reset_handler:
 cpsid i
 ldr r0, =0xe000ed08
 ldr r1, =0x26000
 str r1,[r0]
 dsb
 isb
 ldr r0, =_sidata
 ldr r1, =_sdata
 ldr r2, =_edata
1: cmp r1,r2
 bhs 2f
 ldr r3,[r0],#4
 str r3,[r1],#4
 b 1b
2: ldr r1, =_sbss
 ldr r2, =_ebss
 movs r3,#0
3: cmp r1,r2
 bhs 4f
 str r3,[r1],#4
 b 3b
4: bl firmware_main
.thumb_func
fault: b fault
"#);
#[panic_handler] fn panic(_: &PanicInfo)->! { loop { core::hint::spin_loop(); } }
#[inline(always)] fn r(a:u32)->u32 { unsafe {read_volatile(a as *const u32)} }
#[inline(always)] fn w(a:u32,v:u32){unsafe{write_volatile(a as *mut u32,v)}}
const U:u32=0x40027000; const P:u32=0x40000000; const G:u32=0x50000000; const S:u32=0xe000e010; const R:u32=0x40001000; const T:u32=0x4000a000;
fn barrier(){unsafe{asm!("dmb",options(nostack,preserves_flags))}}
#[repr(align(4))] struct Buf<const N:usize>([u8;N]);
static mut IN:Buf<64>=Buf([0;64]); static mut OUT:Buf<64>=Buf([0;64]); static mut CTRL:Buf<64>=Buf([0;64]); static mut PACKET:Buf<260>=Buf([0;260]);
fn led(x:bool){w(G+if x{0x508}else{0x50c},1<<15)}
fn delay(n:u32){for _ in 0..n{w(S+8,0);while r(S)&0x10000==0{}}}
fn pattern(n:u32){for _ in 0..n{led(true);delay(1);led(false);delay(1)}delay(16)}
fn dma_in(ep:u32,p:*const u8,n:usize){barrier();w(U+0x600+20*ep,p as u32);w(U+0x604+20*ep,n as u32);w(U+0x108+4*ep,0);w(U+4+4*ep,1);while r(U+0x108+4*ep)==0{if r(U+0x100)!=0{return}}w(U+0x108+4*ep,0)}
fn dma_out(ep:u32,p:*mut u8,n:usize)->usize{w(U+0x700+20*ep,p as u32);w(U+0x704+20*ep,n as u32);w(U+0x130+4*ep,0);w(U+0x28+4*ep,1);while r(U+0x130+4*ep)==0{if r(U+0x100)!=0{return 0}}w(U+0x130+4*ep,0);barrier();r(U+0x708+20*ep) as usize}
fn now()->u32{w(T+0x40,1);r(T+0x540)}
fn radio_stop(){w(0xe000e180,2);w(R+0x308,1<<4);w(R+0x200,0);w(R+0x110,0);w(R+0x10,1);for _ in 0..100000{if r(R+0x550)==0{break}}w(R+0x110,0);w(R+0x10c,0);w(0xe000e280,2)}
fn radio_init(){w(R+0xffc,1);radio_stop();w(R+0x504,core::ptr::addr_of_mut!(PACKET) as u32);for (o,v) in [(0x510,3),(0x514,8|(1<<8)),(0x518,255|(3<<16)|(1<<25)),(0x51c,0x89bed600),(0x524,0x8e),(0x530,1),(0x534,3|(1<<8)),(0x538,0x65b),(0x53c,0x555555)]{w(R+o,v)}for (o,v) in [(4,1),(0x504,0),(0x508,3),(0x510,4),(0xc,1),(0,1)]{w(T+o,v)}}
use core::sync::atomic::{AtomicU32,Ordering};
const Q:usize=256;
#[derive(Clone,Copy)] struct Rx { bytes:[u8;39], len:u8, ch:u8, t:u32, rssi:u8, crc:bool }
const EMPTY:Rx=Rx{bytes:[0;39],len:0,ch:0,t:0,rssi:0,crc:false};
static mut QUEUE:[Rx;Q]=[EMPTY;Q];
static HEAD:AtomicU32=AtomicU32::new(0); static TAIL:AtomicU32=AtomicU32::new(0);
static CH:AtomicU32=AtomicU32::new(37); static LOST:AtomicU32=AtomicU32::new(0);
static PEAK:AtomicU32=AtomicU32::new(0); static REARM:AtomicU32=AtomicU32::new(0);
static BAD5:AtomicU32=AtomicU32::new(0); static LONG:AtomicU32=AtomicU32::new(0);

#[no_mangle] extern "C" fn radio_irq(){
 if r(R+0x110)==0{return} w(R+0x110,0);
 if r(R+0x10c)!=0 {w(R+0x10c,0);barrier();let p=core::ptr::addr_of!(PACKET) as *const u8;
 let n=unsafe{read_volatile(p.add(1))} as usize;let crc=r(R+0x400)!=0;
 let mut a=EMPTY;a.len=(n.min(37)+2) as u8;a.ch=CH.load(Ordering::Relaxed) as u8;a.t=r(T+0x544);a.rssi=(r(R+0x548)&127) as u8;a.crc=crc&&n<=37;
 for i in 0..a.len as usize{a.bytes[i]=unsafe{read_volatile(p.add(i))}}
 if n>37{LONG.fetch_add(1,Ordering::Relaxed);}if !a.crc&&a.bytes[0]&15==5{BAD5.fetch_add(1,Ordering::Relaxed);}

 let h=HEAD.load(Ordering::Relaxed);let used=h.wrapping_sub(TAIL.load(Ordering::Acquire));
 if used<Q as u32{unsafe{(core::ptr::addr_of_mut!(QUEUE) as *mut Rx).add(h as usize%Q).write(a)}HEAD.store(h.wrapping_add(1),Ordering::Release);PEAK.fetch_max(used+1,Ordering::Relaxed);}else{LOST.fetch_add(1,Ordering::Relaxed);}
 }
 w(R+0x104,0);w(R+4,1);REARM.fetch_add(1,Ordering::Relaxed);
}
fn pop()->Option<Rx>{let t=TAIL.load(Ordering::Relaxed);if t==HEAD.load(Ordering::Acquire){return None}let a=unsafe{(core::ptr::addr_of!(QUEUE) as *const Rx).add(t as usize%Q).read()};TAIL.store(t.wrapping_add(1),Ordering::Release);Some(a)}
struct State{dma_pending:bool,dwell_us:u32,hold_us:u32,hold_start:Option<u32>,types:[u32;16],all_connections:u32,filter:Option<[u8;6]>,decode:bool,follow:bool,matched:u32,filtered:u32,connections:u32,configured:bool,busy:bool,control_out:bool,coding:[u8;7],remaining:[u8;67],rem:usize,rx_pos:usize,rx_count:usize,line:[u8;64],len:usize,overflow:bool,scanning:bool,automatic:bool,channel:u32,dwell:u32,good:u32,bad:u32,dropped:u32,report:[u8;256],rn:usize,rp:usize}
impl State{
fn new()->Self{Self{dma_pending:false,dwell_us:20000,hold_us:5000,hold_start:None,types:[0;16],all_connections:0,filter:None,decode:false,follow:false,matched:0,filtered:0,connections:0,configured:false,busy:false,control_out:false,coding:[0,0xc2,1,0,0,0,8],remaining:[0;67],rem:0,rx_pos:0,rx_count:0,line:[0;64],len:0,overflow:false,scanning:false,automatic:true,channel:37,dwell:0,good:0,bad:0,dropped:0,report:[0;256],rn:0,rp:0}}
fn reset_rx(&mut self){self.rx_pos=0;self.rx_count=0;self.len=0;self.overflow=false;self.busy=false;self.dma_pending=false;}
fn ctrl(&mut self,p:&[u8]){unsafe{let b=core::ptr::addr_of_mut!(CTRL) as *mut u8;core::ptr::copy_nonoverlapping(p.as_ptr(),b,p.len());dma_in(0,b,p.len())}}
fn reply(&mut self,p:&[u8],max:usize){let n=p.len().min(max);let k=n.min(64);self.rem=n-k;self.remaining[..self.rem].copy_from_slice(&p[k..n]);self.ctrl(&p[..k]);}
fn string(&mut self,p:&[u8],max:usize){let mut b=[0u8;64];let n=p.len().min(31);b[0]=(2+2*n) as u8;b[1]=3;for i in 0..n{b[2+2*i]=p[i]}self.ctrl(&b[..(2+2*n).min(max)]);}
const DEV: &'static [u8]=&[18,1,0,2,2,0,0,64,0xfe,0xca,1,0x40,6,1,1,2,0,1];
const CONF: &'static [u8]=&[9,2,67,0,2,1,0,0x80,50,9,4,0,0,1,2,2,1,0,5,0x24,0,0x10,1,5,0x24,1,0,1,4,0x24,2,2,5,0x24,6,0,1,7,5,0x82,3,8,0,16,9,4,1,0,2,10,0,0,0,7,5,1,2,64,0,0,7,5,0x81,2,64,0,0];
fn setup(&mut self){let t=r(U+0x480);let q=r(U+0x484);let v=r(U+0x488)|(r(U+0x48c)<<8);let idx=r(U+0x490)|(r(U+0x494)<<8);let n=(r(U+0x498)|(r(U+0x49c)<<8)) as usize;self.control_out=false;self.rem=0;
if t==0x80&&q==6{match v>>8{1=>{self.reply(Self::DEV,n);return},2=>{self.reply(Self::CONF,n);return},3=>{match v&255{0=>self.reply(&[4,3,9,4],n),1=>self.string(b"KTYLabs",n),2=>self.string(b"Flux BLE Sniffer",n),_=>{w(U+0x54,1);}}return},_=>{}}}
if t==0&&q==5{w(U+0x50,1);return}if t==0&&q==9&&v<=1{self.configured=v!=0;self.reset_rx();w(U+0x510,if v!=0{7}else{1});w(U+0x514,if v!=0{3}else{1});if v!=0{w(U+0x4a4,0)}w(U+0x50,1);return}
if t==0x80&&q==8{self.ctrl(&[self.configured as u8][..n.min(1)]);return}if t&0x80!=0&&q==0&&t&0x60==0{self.ctrl(&[0,0][..n.min(2)]);return}if t==0x81&&q==10{self.ctrl(&[0][..n.min(1)]);return}if t==1&&q==11&&v==0{w(U+0x50,1);return}if t==0x21&&idx==0&&q==0x20&&n==7{self.control_out=true;w(U+0x4c,1);return}if t==0xa1&&idx==0&&q==0x21{let c=self.coding;self.reply(&c,n);return}if t==0x21&&idx==0&&(q==0x22||q==0x23){w(U+0x50,1);return}w(U+0x54,1);}
fn send(&mut self,p:&[u8]){unsafe{let b=core::ptr::addr_of_mut!(IN) as *mut u8;let n=p.len().min(64);core::ptr::copy_nonoverlapping(p.as_ptr(),b,n);barrier();w(U+0x614,b as u32);w(U+0x618,n as u32);w(U+0x10c,0);w(U+8,1)}self.dma_pending=true;self.busy=true;}
fn put(&mut self,b:u8){if self.rn<256{self.report[self.rn]=b;self.rn+=1}}
fn txt(&mut self,p:&[u8]){for &b in p{self.put(b)}}
fn num(&mut self,mut x:u32){let mut b=[0;10];let mut n=0;loop{b[n]=b'0'+(x%10) as u8;n+=1;x/=10;if x==0{break}}while n>0{n-=1;self.put(b[n])}}
fn hex(&mut self,x:u8){let h=b"0123456789ABCDEF";self.put(h[(x>>4) as usize]);self.put(h[(x&15) as usize]);}
fn radio_start(&mut self){w(R+0x508,match self.channel{37=>2,38=>26,_=>80});w(R+0x554,self.channel);for o in [0x10c,0x110,0x100,0x104]{w(R+o,0)}CH.store(self.channel,Ordering::Relaxed);w(R+0x200,19);w(R+0x304,1<<4);w(0xe000e280,2);w(0xe000e100,2);w(R+4,1);self.dwell=now();self.hold_start=None;}
fn next_channel(&mut self){self.channel=if self.channel==39{37}else{self.channel+1};self.radio_start()}
fn mac(&mut self,a:&[u8]){for i in (0..6).rev(){if i!=5{self.put(b':')}self.hex(a[i]);}}
fn parse_mac(s:&[u8])->Option<[u8;6]>{if s.len()!=17{return None}let mut a=[0;6];for i in 0..6{let j=i*3;if i!=5&&s[j+2]!=b':'{return None}let digit=|b:u8|match b{b'0'..=b'9'=>Some(b-b'0'),b'A'..=b'F'=>Some(b-b'A'+10),b'a'..=b'f'=>Some(b-b'a'+10),_=>None};a[5-i]=(digit(s[j])?<<4)|digit(s[j+1])?;}Some(a)}
fn packet(&mut self,p:&[u8],t:u32,rssi:u32,ch:u32){let ty=p[0]&15;let n=p.len()-2;self.types[ty as usize]=self.types[ty as usize].wrapping_add(1);if ty==5&&n==34{self.all_connections=self.all_connections.wrapping_add(1);}let two=matches!(ty,1|3|5)&&n>=12;let one=matches!(ty,0|1|2|3|4|5|6)&&n>=6;let hit=match self.filter{None=>true,Some(a)=>(one&&p[2..8]==a)||(two&&p[8..14]==a)};if !hit{self.filtered=self.filtered.wrapping_add(1);return}self.matched=self.matched.wrapping_add(1);let conn=ty==5&&n==34;if conn{self.connections=self.connections.wrapping_add(1)}if self.rp!=self.rn||!self.configured{self.dropped=self.dropped.wrapping_add(1);return}self.rp=0;self.rn=0;self.txt(if conn&&self.follow{b"CONNECT"}else{b"ADV"});self.txt(b" t_us=");self.num(t);self.txt(b" ch=");self.num(ch);self.txt(b" rssi=-");self.num(rssi);if self.decode||conn&&self.follow{self.txt(b" type=");self.txt(match ty{0=>b"ADV_IND",1=>b"ADV_DIRECT_IND",2=>b"ADV_NONCONN_IND",3=>b"SCAN_REQ",4=>b"SCAN_RSP",5=>b"CONNECT_IND",6=>b"ADV_SCAN_IND",7=>b"ADV_EXT_IND",_=>b"UNKNOWN"});if one{self.txt(if matches!(ty,3|5){b" initiator="}else{b" advertiser="});self.mac(&p[2..8]);}if two{self.txt(b" target=");self.mac(&p[8..14]);}if conn&&self.follow{self.txt(b" aa=");for i in (14..18).rev(){self.hex(p[i])}self.txt(b" crc=");for i in (18..21).rev(){self.hex(p[i])}self.txt(b" interval=");self.num(u16::from_le_bytes([p[24],p[25]]) as u32);self.txt(b" hop=");self.num((p[35]&31) as u32);}}self.txt(b" pdu=");for &b in p{self.hex(b)}self.txt(b"\r\n");}
fn rotate_due(&self,t:u32)->bool{self.automatic&&t.wrapping_sub(self.dwell)>=self.dwell_us&&self.hold_start.map_or(true,|h|t.wrapping_sub(h)>=self.hold_us)}
fn capture(&mut self){
 if self.scanning&&self.rotate_due(now()){
 if r(R+0x104)==0||r(R+0x10c)!=0{radio_stop();self.next_channel();}}
 if self.rp!=self.rn{return}
 for _ in 0..32{let a=match pop(){Some(a)=>a,None=>break};if a.crc{self.good=self.good.wrapping_add(1);if self.follow&&a.bytes[0]&15==0&&a.len>=8&&self.filter.map_or(false,|f|a.bytes[2..8]==f)&&a.ch as u32==self.channel{self.hold_start=Some(a.t);}self.packet(&a.bytes[..a.len as usize],a.t,a.rssi as u32,a.ch as u32);}else{self.bad=self.bad.wrapping_add(1);}if self.rp!=self.rn{break}}
}
fn decimal(s:&[u8])->Option<u32>{if s.is_empty(){return None}let mut v=0u32;for &b in s{if !b.is_ascii_digit(){return None}v=v.checked_mul(10)?.checked_add((b-b'0') as u32)?;}Some(v)}
fn command(&mut self)->&'static [u8]{let line=self.line;let cmd=&line[..self.len];if cmd.starts_with(b"dwell:"){return match Self::decimal(&cmd[6..]){Some(v) if (1..=1000).contains(&v)=>{self.dwell_us=v*1000;b"OK dwell\r\n"},_=>b"ERR dwell 1..1000 ms\r\n"}}if cmd.starts_with(b"hold:"){return match Self::decimal(&cmd[5..]){Some(v) if v<=100=>{self.hold_us=v*1000;self.hold_start=None;b"OK hold\r\n"},_=>b"ERR hold 0..100 ms\r\n"}}if cmd.starts_with(b"filter:")&&cmd!=b"filter:off"&&cmd!=b"filter:?"{return match Self::parse_mac(&cmd[7..]){Some(a)=>{self.filter=Some(a);b"OK filter\r\n"},None=>b"ERR invalid MAC\r\n"}}match cmd{b"filter:off"=>{self.filter=None;b"OK filter off\r\n"},b"filter:?"=>{self.rp=0;self.rn=0;self.txt(b"FILTER ");match self.filter{Some(a)=>self.mac(&a),None=>self.txt(b"off")}self.txt(b"\r\n");b"OK filter\r\n"},b"decode:1"=>{self.decode=true;b"OK decode on\r\n"},b"decode:0"=>{self.decode=false;b"OK decode off\r\n"},b"follow:1"=>{self.follow=true;b"OK connection detection armed (no hopping)\r\n"},b"follow:0"=>{self.follow=false;b"OK connection detection off\r\n"},b"stats:reset"=>{if self.scanning{return b"ERR stop scan first\r\n"}TAIL.store(HEAD.load(Ordering::Acquire),Ordering::Release);for c in [&LOST,&PEAK,&REARM,&BAD5,&LONG]{c.store(0,Ordering::Relaxed);}self.good=0;self.bad=0;self.dropped=0;self.matched=0;self.filtered=0;self.connections=0;self.all_connections=0;self.types=[0;16];b"OK stats reset\r\n"},b"ping"=>b"pong\r\n",b"version"=>b"Flux BLE Sniffer 0.1.10\r\n",b"info"=>b"nRF52840 BLE advertising sniffer\r\n",b"scan:1"=>{if !self.scanning{self.scanning=true;self.radio_start()}b"OK scan started\r\n"},b"scan:0"=>{self.scanning=false;radio_stop();b"OK scan stopped\r\n"},b"channel:37"|b"channel:38"|b"channel:39"|b"channel:auto"=>{if self.scanning{radio_stop()}self.automatic=&self.line[..self.len]==b"channel:auto";self.channel=if self.automatic{37}else{30+(self.line[9]-b'0') as u32};if self.scanning{self.radio_start()}b"OK channel\r\n"},b"stats:radio"=>{self.rp=0;self.rn=0;self.txt(b"RADIO queue_peak=");self.num(PEAK.load(Ordering::Relaxed));self.txt(b" overflow=");self.num(LOST.load(Ordering::Relaxed));self.txt(b" rearm=");self.num(REARM.load(Ordering::Relaxed));self.txt(b" bad_type5=");self.num(BAD5.load(Ordering::Relaxed));self.txt(b" length_gt37=");self.num(LONG.load(Ordering::Relaxed));self.txt(b" pending=");self.num(HEAD.load(Ordering::Acquire).wrapping_sub(TAIL.load(Ordering::Relaxed)));self.txt(b"\r\n");b"OK stats radio\r\n"},b"stats:types"=>{self.rp=0;self.rn=0;self.txt(b"TYPES");for i in 0..16{self.txt(b" ");self.num(i as u32);self.txt(b"=");self.num(self.types[i]);}self.txt(b"\r\n");b"OK stats types\r\n"},b"stats"=>{self.rp=0;self.rn=0;self.txt(b"STATS good=");self.num(self.good);self.txt(b" bad=");self.num(self.bad);self.txt(b" dropped=");self.num(self.dropped);self.txt(b" matched=");self.num(self.matched);self.txt(b" filtered=");self.num(self.filtered);self.txt(b" connections=");self.num(self.connections);self.txt(b" all_connections=");self.num(self.all_connections);self.txt(b"\r\n");b"OK stats\r\n"},_=>b"ERR unknown command\r\n"}}
}
#[no_mangle] extern "C" fn firmware_main()->!{let mut s=State::new();let mut ticks=0;let mut phase=false;w(G+0x50c,1<<15);w(G+0x73c,3);w(S,0);w(S+4,6399999);w(S+8,0);w(S,5);for _ in 0..5{led(true);delay(5);led(false);delay(5)}w(P+0x100,0);w(P,1);let mut i=0;while r(P+0x40c)&0x10001!=0x10001{if i==20{loop{pattern(5)}}delay(1);i+=1}while r(P+0x438)&1==0{pattern(1)}w(U+0x400,0x800);w(U+0x100,0);w(U+0x500,1);while r(P+0x438)&2==0{pattern(2)}while r(U+0x400)&0x800==0{pattern(3)}for (o,v) in [(0x510,1),(0x514,1),(0x15c,0),(0x128,0),(0x160,0),(0x46c,0xffffffff),(0x504,1)]{w(U+o,v)}radio_init();w(0x4001f510,R+0x10c);w(0x4001f514,T+0x44);w(0x4001f504,1);unsafe{asm!("cpsie i",options(nostack,preserves_flags))}loop{
if r(U+0x100)!=0{s.scanning=false;radio_stop();s.rn=0;s.rp=0;w(U+0x100,0);s.reset_rx();s.configured=false;s.control_out=false;s.rem=0;w(U+0x510,1);w(U+0x514,1);w(U+0x46c,0xffffffff)}
if s.dma_pending{if r(U+0x10c)!=0{w(U+0x10c,0);s.dma_pending=false;}else{continue}}
if r(U+0x15c)!=0{w(U+0x15c,0);w(U+0x128,0);s.setup()}
if r(U+0x128)!=0{w(U+0x128,0);if s.control_out{unsafe{let p=core::ptr::addr_of_mut!(CTRL) as *mut u8;if dma_out(0,p,7)==7{for i in 0..7{s.coding[i]=read_volatile(p.add(i))}}}s.control_out=false;w(U+0x50,1)}else if s.rem!=0{let b=s.remaining;let n=s.rem;s.reply(&b[..n],n)}else{w(U+0x50,1)}}
if r(U+0x160)!=0{w(U+0x160,0)}let st=r(U+0x46c);if st&2!=0{w(U+0x46c,2);s.busy=false}
if s.configured&&!s.busy&&s.rp==s.rn&&(s.scanning||HEAD.load(Ordering::Acquire)==TAIL.load(Ordering::Relaxed)){if s.rx_pos==s.rx_count&&st&0x20000!=0{let count=(r(U+0x4a4)&0x7f) as usize;w(U+0x46c,0x20000);s.rx_pos=0;s.rx_count=0;if count>0&&count<=64{let got=dma_out(1,core::ptr::addr_of_mut!(OUT) as *mut u8,count);if got<=count{s.rx_count=got}}if s.rx_count==0{w(U+0x4a4,0)}}while s.rx_pos<s.rx_count&&!s.busy{let b=unsafe{read_volatile((core::ptr::addr_of!(OUT) as *const u8).add(s.rx_pos))};s.rx_pos+=1;if b==13||b==10{if s.len!=0||s.overflow{let response=if s.overflow{&b"ERR line too long\r\n"[..]}else{s.command()};s.len=0;s.overflow=false;s.send(response)}}else if !s.overflow{if s.len<63{s.line[s.len]=b;s.len+=1}else{s.overflow=true}}}if s.rx_count!=0&&s.rx_pos==s.rx_count{s.rx_count=0;s.rx_pos=0;w(U+0x4a4,0)}}
s.capture();if s.configured&&!s.busy&&s.rp<s.rn{let n=(s.rn-s.rp).min(64);let mut b=[0;64];b[..n].copy_from_slice(&s.report[s.rp..s.rp+n]);s.rp+=n;s.send(&b[..n])}if r(S)&0x10000!=0{ticks+=1;if ticks>=if s.configured{5}else{1}{ticks=0;phase=!phase;led(phase)}}
}}
