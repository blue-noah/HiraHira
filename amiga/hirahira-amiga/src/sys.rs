//! I binding ad AmigaOS, scritti a mano: solo le funzioni che servono al gioco.
//!
//! Ogni funzione di libreria si chiama con la base della libreria in a6 e gli argomenti in
//! registri dati e indirizzi, a un offset negativo dalla base (LVO). Gli offset e i registri sono
//! quelli dei file `.fd` dell'NDK 3.2; gli offset delle strutture, quelli degli header dell'NDK,
//! misurati con amiga-gcc. La chiamata vera la fa `amiga_call`, in `call.s`.

use core::ptr;

/// I registri di una chiamata: d0–d7 e a0–a5. a6 è la base della libreria.
#[repr(C)]
#[derive(Debug, Default)]
pub struct Regs {
    /// d0–d7.
    pub d: [u32; 8],
    /// a0–a5.
    pub a: [u32; 6],
}

unsafe extern "C" {
    fn amiga_call(regs: *mut Regs, base: *mut u8, offset: i32) -> u32;
    fn hirahira_call4(base: *mut u8, offset: i32, d0: u32, d1: u32, a0: u32, a1: u32) -> u32;
}

/// Un puntatore di AmigaOS: libreria, schermo, finestra, porta, BitMap.
pub type Ptr = *mut u8;

/// Un indirizzo come lo vogliono i registri.
fn reg<T>(pointer: *const T) -> u32 {
    pointer as u32
}

/// Chiama la funzione a `offset` della libreria `base`.
///
/// # Safety
///
/// `base` è una libreria aperta, `offset` una sua funzione e i registri i suoi argomenti.
unsafe fn call(base: Ptr, offset: i32, regs: &mut Regs) -> u32 {
    // SAFETY: lo garantisce chi chiama.
    unsafe { amiga_call(regs, base, offset) }
}

/// Come [`call`] per una funzione che prende al più d0, d1, a0 e a1, in quest'ordine in `args`:
/// senza [`Regs`], per le chiamate di ogni giro.
///
/// # Safety
///
/// Come [`call`]; la funzione non legge altri registri e, come vuole AmigaOS, cambia solo d0,
/// d1, a0 e a1.
unsafe fn call4(base: Ptr, offset: i32, [d0, d1, a0, a1]: [u32; 4]) -> u32 {
    // SAFETY: lo garantisce chi chiama.
    unsafe { hirahira_call4(base, offset, d0, d1, a0, a1) }
}

/// Legge un `u32` a `offset` byte da `base`.
///
/// # Safety
///
/// L'indirizzo è valido e allineato a 2.
#[allow(clippy::cast_ptr_alignment, reason = "sul 68k un u32 è allineato a 2, come chiede chi chiama")]
pub unsafe fn peek32(base: Ptr, offset: usize) -> u32 {
    // SAFETY: lo garantisce chi chiama; il 68020 legge i long allineati a 2.
    unsafe { ptr::read_volatile(base.add(offset).cast::<u32>()) }
}

/// Legge un `u16` a `offset` byte da `base`.
///
/// # Safety
///
/// L'indirizzo è valido e allineato a 2.
#[allow(clippy::cast_ptr_alignment, reason = "l'allineamento lo garantisce chi chiama")]
pub unsafe fn peek16(base: Ptr, offset: usize) -> u16 {
    // SAFETY: lo garantisce chi chiama.
    unsafe { ptr::read_volatile(base.add(offset).cast::<u16>()) }
}

/// Legge un byte a `offset` da `base`.
///
/// # Safety
///
/// L'indirizzo è valido.
pub unsafe fn peek8(base: Ptr, offset: usize) -> u8 {
    // SAFETY: lo garantisce chi chiama.
    unsafe { ptr::read_volatile(base.add(offset)) }
}

/// Scrive un `u32` a `offset` byte da `base`.
///
/// # Safety
///
/// L'indirizzo è valido, allineato a 2, e nessun altro lo sta usando.
#[allow(clippy::cast_ptr_alignment, reason = "sul 68k un u32 è allineato a 2, come chiede chi chiama")]
pub unsafe fn poke32(base: Ptr, offset: usize, value: u32) {
    // SAFETY: lo garantisce chi chiama.
    unsafe { ptr::write_volatile(base.add(offset).cast::<u32>(), value) }
}

/// Scrive un `u16` a `offset` byte da `base`.
///
/// # Safety
///
/// L'indirizzo è valido, allineato a 2, e nessun altro lo sta usando.
#[allow(clippy::cast_ptr_alignment, reason = "l'allineamento lo garantisce chi chiama")]
pub unsafe fn poke16(base: Ptr, offset: usize, value: u16) {
    // SAFETY: lo garantisce chi chiama.
    unsafe { ptr::write_volatile(base.add(offset).cast::<u16>(), value) }
}

/// Le strutture di AmigaOS, per offset.
pub mod offsets {
    /// `struct Window`: la porta dei messaggi IDCMP.
    pub const WINDOW_USER_PORT: usize = 86;
    /// `struct ViewPort`: la ColorMap.
    pub const VIEW_PORT_COLOR_MAP: usize = 4;
    /// `struct ViewPort`: le istruzioni del sistema per il ViewPort, `DspIns`.
    pub const VIEW_PORT_DSP_INS: usize = 8;
    /// `struct CopList`: dove cominciano le istruzioni nelle liste del copper dei semiquadri
    /// lunghi e corti.
    pub const COP_LIST_L_START: usize = 20;
    pub const COP_LIST_S_START: usize = 24;
    /// `struct ViewPort`: la lista del copper nostra, `UCopIns`.
    pub const VIEW_PORT_U_COP_INS: usize = 20;
    /// `struct UCopList`: quanto è grande.
    pub const U_COP_LIST_SIZE: u32 = 12;
    /// `struct SimpleSprite`: quanto è grande.
    pub const SIMPLE_SPRITE_SIZE: usize = 12;
    /// `struct Screen`: il ViewPort.
    pub const SCREEN_VIEW_PORT: usize = 44;
    /// `struct GfxBase`: i bit del chipset acceso.
    pub const GFX_CHIP_REV_BITS: usize = 236;
    /// `struct IntuiMessage`: la classe e il codice.
    pub const MESSAGE_CLASS: usize = 20;
    /// `struct IntuiMessage`: il codice del tasto.
    pub const MESSAGE_CODE: usize = 24;
    /// `struct ScreenBuffer`: la BitMap.
    pub const BUFFER_BIT_MAP: usize = 0;
    /// `struct BitMap`: byte per riga.
    pub const BIT_MAP_BYTES_PER_ROW: usize = 0;
    /// `struct BitMap`: i piani.
    pub const BIT_MAP_PLANES: usize = 8;
    /// `struct Task`: i limiti della pila.
    pub const TASK_SP_LOWER: usize = 58;
    /// `struct Task`: il limite alto della pila.
    pub const TASK_SP_UPPER: usize = 62;
    /// `struct Process`: la porta dei messaggi, dove arriva quello del Workbench.
    pub const PROCESS_MSG_PORT: usize = 92;
    /// `struct Process`: la CLI, zero se il programma parte dal Workbench.
    pub const PROCESS_CLI: usize = 172;
    /// `struct IORequest`: il device aperto.
    pub const IO_DEVICE: usize = 20;
    /// `struct timerequest`: quanto è grande.
    pub const TIME_REQUEST_SIZE: usize = 40;
    /// `struct FileHandle`: la porta del gestore del file, e il suo argomento per i pacchetti.
    pub const FILE_HANDLE_TYPE: usize = 8;
    pub const FILE_HANDLE_ARG1: usize = 36;
    /// `struct StandardPacket`: il messaggio, poi il pacchetto. Del messaggio il nome, che punta
    /// al pacchetto, la porta della risposta e la misura; del pacchetto il messaggio, la porta
    /// della risposta, l'azione, i due risultati e i primi tre argomenti.
    pub const STANDARD_PACKET_SIZE: u32 = 68;
    pub const MESSAGE_NAME: usize = 10;
    pub const MESSAGE_REPLY_PORT: usize = 14;
    pub const MESSAGE_LENGTH: usize = 18;
    pub const PACKET: usize = 20;
    pub const PACKET_LINK: usize = 20;
    pub const PACKET_PORT: usize = 24;
    pub const PACKET_TYPE: usize = 28;
    pub const PACKET_RES1: usize = 32;
    pub const PACKET_ARG1: usize = 40;
    pub const PACKET_ARG2: usize = 44;
    pub const PACKET_ARG3: usize = 48;
}

/// exec.library: la base sta all'indirizzo 4.
pub mod exec {
    use super::{Ptr, Regs, call, reg};

    /// Memoria che il chipset legge.
    pub const MEMF_CHIP: u32 = 1 << 1;
    /// Memoria azzerata.
    pub const MEMF_CLEAR: u32 = 1 << 16;
    /// Memoria qualsiasi, condivisa.
    pub const MEMF_PUBLIC: u32 = 1;

    /// La base di exec.library.
    #[must_use]
    pub fn base() -> Ptr {
        // SAFETY: AbsExecBase, all'indirizzo 4, c'è su ogni Amiga.
        unsafe { core::ptr::read_volatile(4 as *const Ptr) }
    }

    fn exec(offset: i32, regs: &mut Regs) -> u32 {
        // SAFETY: exec è sempre aperta; ogni funzione qui sotto passa i suoi argomenti.
        unsafe { call(base(), offset, regs) }
    }

    /// Come `exec` con [`call4`](super::call4).
    fn exec4(offset: i32, args: [u32; 4]) -> u32 {
        // SAFETY: exec è sempre aperta; ogni funzione qui sotto passa i suoi argomenti, al più
        // d0, d1, a0 e a1.
        unsafe { super::call4(base(), offset, args) }
    }

    /// `OpenLibrary(name, version)`: nulla se manca. `name` finisce con uno zero.
    #[must_use]
    pub fn open_library(name: &[u8], version: u32) -> Ptr {
        let mut regs = Regs::default();
        regs.a[1] = reg(name.as_ptr());
        regs.d[0] = version;
        exec(-552, &mut regs) as Ptr
    }

    /// `CloseLibrary(library)`.
    ///
    /// # Safety
    ///
    /// `library` è aperta e non si usa più.
    pub unsafe fn close_library(library: Ptr) {
        let mut regs = Regs::default();
        regs.a[1] = reg(library);
        exec(-414, &mut regs);
    }

    /// `AllocMem(size, flags)`: nulla se non c'è memoria.
    #[must_use]
    pub fn alloc_mem(size: u32, flags: u32) -> Ptr {
        let mut regs = Regs::default();
        regs.d[0] = size;
        regs.d[1] = flags;
        exec(-198, &mut regs) as Ptr
    }

    /// Il blocco libero più grande, per [`avail_mem`].
    pub const MEMF_LARGEST: u32 = 1 << 17;

    /// `AvailMem(flags)`: la memoria libera di quel tipo, o il blocco più grande.
    #[must_use]
    pub fn avail_mem(flags: u32) -> u32 {
        let mut regs = Regs::default();
        regs.d[1] = flags;
        exec(-216, &mut regs)
    }

    /// `FreeMem(memory, size)`.
    ///
    /// # Safety
    ///
    /// `memory` viene da [`alloc_mem`] con la stessa misura, e non si usa più.
    pub unsafe fn free_mem(memory: Ptr, size: u32) {
        let mut regs = Regs::default();
        regs.a[1] = reg(memory);
        regs.d[0] = size;
        exec(-210, &mut regs);
    }

    /// `FindTask(NULL)`: il processo che gira.
    #[must_use]
    pub fn this_task() -> Ptr {
        exec4(-294, [0; 4]) as Ptr
    }

    /// `SetTaskPri(task, priority)`: la priorità nuova del task, e restituisce quella di prima.
    pub fn set_task_pri(task: Ptr, priority: i8) -> i8 {
        let mut regs = Regs::default();
        regs.a[1] = reg(task);
        regs.d[0] = i32::from(priority).cast_unsigned();
        // Il valore di prima è un BYTE in d0: contano solo gli 8 bit bassi.
        exec(-300, &mut regs).to_le_bytes()[0].cast_signed()
    }

    /// `Wait(signals)`: aspetta uno dei segnali.
    #[must_use]
    pub fn wait(signals: u32) -> u32 {
        exec4(-318, [signals, 0, 0, 0])
    }

    /// `AllocSignal(-1)`: un segnale libero del task, o −1 se non ce ne sono.
    #[must_use]
    pub fn alloc_signal() -> i32 {
        let mut regs = Regs::default();
        regs.d[0] = u32::MAX;
        exec(-330, &mut regs).cast_signed()
    }

    /// `FreeSignal(signal)`.
    pub fn free_signal(signal: i32) {
        let mut regs = Regs::default();
        regs.d[0] = signal.cast_unsigned();
        exec(-336, &mut regs);
    }

    /// `SetSignal(new, mask)`: cambia i segnali in `mask` e dà quelli di prima.
    #[allow(clippy::must_use_candidate, reason = "si chiama anche solo per cambiare i segnali")]
    pub fn set_signal(new: u32, mask: u32) -> u32 {
        exec4(-306, [new, mask, 0, 0])
    }

    /// `GetMsg(port)`: il prossimo messaggio, nulla se non ce ne sono.
    ///
    /// # Safety
    ///
    /// `port` è una porta valida.
    pub unsafe fn get_msg(port: Ptr) -> Ptr {
        exec4(-372, [0, 0, reg(port), 0]) as Ptr
    }

    /// `ReplyMsg(message)`.
    ///
    /// # Safety
    ///
    /// `message` è arrivato con [`get_msg`] e non si usa più.
    pub unsafe fn reply_msg(message: Ptr) {
        exec4(-378, [0, 0, 0, reg(message)]);
    }

    /// `PutMsg(port, message)`: manda `message` a `port`.
    ///
    /// # Safety
    ///
    /// `port` è una porta valida e `message` un messaggio nostro, che vive finché torna.
    pub unsafe fn put_msg(port: Ptr, message: Ptr) {
        let mut regs = Regs::default();
        regs.a[0] = reg(port);
        regs.a[1] = reg(message);
        exec(-366, &mut regs);
    }

    /// `WaitPort(port)`: aspetta un messaggio senza toglierlo.
    ///
    /// # Safety
    ///
    /// `port` è una porta valida.
    pub unsafe fn wait_port(port: Ptr) {
        let mut regs = Regs::default();
        regs.a[0] = reg(port);
        exec(-384, &mut regs);
    }

    /// `Forbid()`: niente cambi di task fino all'uscita, per rispondere al Workbench.
    pub fn forbid() {
        exec4(-132, [0; 4]);
    }

    /// `Permit()`: di nuovo i cambi di task, dopo [`forbid`].
    pub fn permit() {
        exec4(-138, [0; 4]);
    }

    /// La cache dei dati del 68030, nei bit di `CacheControl`.
    pub const CACRF_ENABLE_D: u32 = 1 << 8;
    /// Il riempimento a raffica della cache dei dati.
    pub const CACRF_DBE: u32 = 1 << 12;

    /// `CacheControl(bits, mask)`: cambia i bit della cache in `mask` e dà quelli di prima.
    ///
    /// Sulle acceleratrici del 1200 la scheda dice al 68030 di non tenere in cache la Chip RAM e
    /// i registri dei chip, con il segnale CIIN: la cache dei dati vale solo per la Fast RAM.
    #[must_use]
    pub fn cache_control(bits: u32, mask: u32) -> u32 {
        let mut regs = Regs::default();
        regs.d[0] = bits;
        regs.d[1] = mask;
        exec(-648, &mut regs)
    }

    /// `CreateMsgPort()`: nulla se manca la memoria o un segnale.
    #[must_use]
    pub fn create_msg_port() -> Ptr {
        exec(-666, &mut Regs::default()) as Ptr
    }

    /// `DeleteMsgPort(port)`.
    ///
    /// # Safety
    ///
    /// `port` viene da [`create_msg_port`], è vuota e non si usa più.
    pub unsafe fn delete_msg_port(port: Ptr) {
        let mut regs = Regs::default();
        regs.a[0] = reg(port);
        exec(-672, &mut regs);
    }

    /// `OpenDevice(name, unit, request, flags)`: vero se si è aperto.
    ///
    /// # Safety
    ///
    /// `request` è una richiesta di I/O abbastanza grande per il device.
    pub unsafe fn open_device(name: &[u8], unit: u32, request: Ptr, flags: u32) -> bool {
        let mut regs = Regs::default();
        regs.a[0] = reg(name.as_ptr());
        regs.d[0] = unit;
        regs.a[1] = reg(request);
        regs.d[1] = flags;
        // Conta il byte basso, io_Error.
        exec(-444, &mut regs).to_be_bytes()[3] == 0
    }

    /// `CloseDevice(request)`.
    ///
    /// # Safety
    ///
    /// `request` ha aperto il device con [`open_device`].
    pub unsafe fn close_device(request: Ptr) {
        let mut regs = Regs::default();
        regs.a[1] = reg(request);
        exec(-450, &mut regs);
    }

    /// `CopyMem(source, destination, size)`.
    ///
    /// # Safety
    ///
    /// Le due aree sono valide per `size` byte e non si sovrappongono.
    pub unsafe fn copy_mem(source: *const u8, destination: Ptr, size: u32) {
        let mut regs = Regs::default();
        regs.a[0] = reg(source);
        regs.a[1] = reg(destination);
        regs.d[0] = size;
        exec(-624, &mut regs);
    }
}

/// graphics.library.
pub mod graphics {
    use super::{Ptr, Regs, call, call4, reg};

    /// Il modo PAL lowres.
    pub const PAL_LORES: u32 = 0x0002_1000;
    /// `PAL_MONITOR_ID | HIRESLACE_KEY`: hires interlacciato, 640 × 512.
    pub const PAL_HIRES_LACE: u32 = 0x0002_9004;
    /// `SETCHIPREV_BEST`: il chipset migliore che c'è.
    pub const CHIP_REV_BEST: u32 = 0xFFFF_FFFF;
    /// `GFXF_AA_ALICE`: AGA acceso.
    pub const AA_ALICE: u8 = 4;
    /// `BMF_DISPLAYABLE`.
    pub const BMF_DISPLAYABLE: u32 = 1 << 1;
    /// `VTAG_SPEVEN_BASE_SET`: il primo colore degli sprite pari.
    pub const VTAG_SPEVEN_BASE_SET: u32 = 0x8000_002C;
    /// `VTAG_SPODD_BASE_SET`: il primo colore degli sprite dispari e di quelli uniti.
    pub const VTAG_SPODD_BASE_SET: u32 = 0x8000_002D;
    /// `BMF_CLEAR`.
    pub const BMF_CLEAR: u32 = 1;
    /// La copia semplice, `ABC|ABNC`.
    pub const MINTERM_COPY: u32 = 0xC0;

    /// graphics.library, aperta.
    #[derive(Clone, Copy, Debug)]
    pub struct Graphics(pub Ptr);

    impl Graphics {
        fn call(self, offset: i32, regs: &mut Regs) -> u32 {
            // SAFETY: la libreria è aperta per tutta la vita del valore; le funzioni qui sotto
            // passano i loro argomenti.
            unsafe { call(self.0, offset, regs) }
        }

        /// `WaitTOF()`: aspetta il prossimo vertical blank.
        pub fn wait_tof(self) {
            // SAFETY: la libreria è aperta per tutta la vita del valore; WaitTOF non ha argomenti.
            unsafe { call4(self.0, -270, [0; 4]) };
        }

        /// `WaitBlit()`: aspetta che il blitter finisca.
        pub fn wait_blit(self) {
            // SAFETY: come sopra.
            unsafe { call4(self.0, -228, [0; 4]) };
        }

        /// `SetChipRev(want)`.
        pub fn set_chip_rev(self, want: u32) {
            let mut regs = Regs::default();
            regs.d[0] = want;
            self.call(-888, &mut regs);
        }

        /// `AllocBitMap(width, height, depth, flags, friend)`: nulla se non c'è memoria.
        #[must_use]
        pub fn alloc_bit_map(self, size: (u32, u32), depth: u32, flags: u32, friend: Ptr) -> Ptr {
            let mut regs = Regs::default();
            regs.d[0] = size.0;
            regs.d[1] = size.1;
            regs.d[2] = depth;
            regs.d[3] = flags;
            regs.a[0] = reg(friend);
            self.call(-918, &mut regs) as Ptr
        }

        /// `FreeBitMap(bit_map)`.
        ///
        /// # Safety
        ///
        /// `bit_map` viene da [`Graphics::alloc_bit_map`], nessuna blittata la usa più.
        pub unsafe fn free_bit_map(self, bit_map: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(bit_map);
            self.call(-924, &mut regs);
        }

        /// `BltBitMap(source, sx, sy, destination, dx, dy, width, height, minterm, 0xFF, NULL)`.
        ///
        /// # Safety
        ///
        /// Le due BitMap sono valide e i rettangoli ci stanno dentro.
        pub unsafe fn blt_bit_map(
            self,
            source: Ptr,
            from: (u32, u32),
            destination: Ptr,
            to: (u32, u32),
            size: (u32, u32),
            minterm: u32,
        ) {
            let mut regs = Regs::default();
            regs.a[0] = reg(source);
            regs.d[0] = from.0;
            regs.d[1] = from.1;
            regs.a[1] = reg(destination);
            regs.d[2] = to.0;
            regs.d[3] = to.1;
            regs.d[4] = size.0;
            regs.d[5] = size.1;
            regs.d[6] = minterm;
            regs.d[7] = 0xFF;
            self.call(-30, &mut regs);
        }

        /// `LoadRGB32(view_port, table)`.
        ///
        /// # Safety
        ///
        /// `view_port` è valido e `table` è una tavola di `LoadRGB32` finita con uno zero.
        pub unsafe fn load_rgb32(self, view_port: Ptr, table: *const u32) {
            let mut regs = Regs::default();
            regs.a[0] = reg(view_port);
            regs.a[1] = reg(table);
            self.call(-882, &mut regs);
        }

        /// `UCopperListInit(list, instructions)`: prepara una lista del copper nostra.
        ///
        /// # Safety
        ///
        /// `list` è una `UCopList` azzerata.
        pub unsafe fn u_copper_list_init(self, list: Ptr, instructions: u32) -> Ptr {
            let mut regs = Regs::default();
            regs.a[0] = reg(list);
            regs.d[0] = instructions;
            self.call(-594, &mut regs) as Ptr
        }

        /// `CWait(list, v, h)` e `CBump(list)`: aspetta la riga `v` del ViewPort.
        ///
        /// # Safety
        ///
        /// `list` viene da [`Graphics::u_copper_list_init`] e ha posto.
        pub unsafe fn c_wait(self, list: Ptr, v: u32, h: u32) {
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            regs.d[0] = v;
            regs.d[1] = h;
            self.call(-378, &mut regs);
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            self.call(-366, &mut regs);
        }

        /// `CMove(list, register, value)` e `CBump(list)`: scrive un registro del chipset.
        ///
        /// # Safety
        ///
        /// `list` viene da [`Graphics::u_copper_list_init`] e ha posto.
        pub unsafe fn c_move(self, list: Ptr, register: u32, value: u32) {
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            regs.d[0] = register;
            regs.d[1] = value;
            self.call(-372, &mut regs);
            let mut regs = Regs::default();
            regs.a[1] = reg(list);
            self.call(-366, &mut regs);
        }

        /// `GetSprite(sprite, number)`: il numero preso, o −1 se è già di altri.
        ///
        /// # Safety
        ///
        /// `sprite` è una `SimpleSprite` nostra, che vive finché lo sprite è preso.
        pub unsafe fn get_sprite(self, sprite: Ptr, number: u32) -> i32 {
            let mut regs = Regs::default();
            regs.a[0] = reg(sprite);
            regs.d[0] = number;
            self.call(-408, &mut regs).cast_signed()
        }

        /// `FreeSprite(number)`.
        pub fn free_sprite(self, number: u32) {
            let mut regs = Regs::default();
            regs.d[0] = number;
            self.call(-414, &mut regs);
        }

        /// `VideoControl(color_map, tags)`: zero se è andata.
        ///
        /// # Safety
        ///
        /// `color_map` è quella di un ViewPort e `tags` finisce con zero.
        pub unsafe fn video_control(self, color_map: Ptr, tags: &[u32]) -> u32 {
            let mut regs = Regs::default();
            regs.a[0] = reg(color_map);
            regs.a[1] = reg(tags.as_ptr());
            self.call(-708, &mut regs)
        }

        /// `QBlit(node)`: mette in coda un nodo di blit, che il sistema fa quando il blitter è
        /// libero.
        ///
        /// # Safety
        ///
        /// `node` è una `bltnode` valida, che vive finché il sistema chiama la sua pulizia.
        pub unsafe fn q_blit(self, node: Ptr) {
            // SAFETY: la libreria è aperta; il nodo lo garantisce chi chiama, in a1.
            unsafe { call4(self.0, -276, [0, 0, 0, reg(node)]) };
        }

        /// `VBeamPos()`: la riga del fascio, adesso.
        #[must_use]
        pub fn v_beam_pos(self) -> u32 {
            self.call(-384, &mut Regs::default())
        }
        /// `FindDisplayInfo(mode)`: nulla se il modo non c'è.
        #[must_use]
        pub fn find_display_info(self, mode: u32) -> Ptr {
            let mut regs = Regs::default();
            regs.d[0] = mode;
            self.call(-726, &mut regs) as Ptr
        }

        /// `GetDisplayInfoData(handle, buffer, size, DTAG_DIMS, mode)`: i byte scritti.
        ///
        /// # Safety
        ///
        /// `handle` viene da [`Graphics::find_display_info`] e `buffer` è grande `size`.
        pub unsafe fn get_dimensions(self, handle: Ptr, buffer: Ptr, size: u32, mode: u32) -> u32 {
            let mut regs = Regs::default();
            regs.a[0] = reg(handle);
            regs.a[1] = reg(buffer);
            regs.d[0] = size;
            regs.d[1] = 0x8000_1000;
            regs.d[2] = mode;
            self.call(-756, &mut regs)
        }
    }
}

/// intuition.library.
pub mod intuition {
    use super::{Ptr, Regs, call, reg};

    /// `TAG_DONE`.
    pub const TAG_DONE: u32 = 0;
    const SA: u32 = 0x8000_0000 + 32;
    /// `SA_Width`.
    pub const SA_WIDTH: u32 = SA + 0x03;
    /// `SA_Height`.
    pub const SA_HEIGHT: u32 = SA + 0x04;
    /// `SA_Depth`.
    pub const SA_DEPTH: u32 = SA + 0x05;
    /// `SA_Title`.
    pub const SA_TITLE: u32 = SA + 0x08;
    /// `SA_Type`.
    pub const SA_TYPE: u32 = SA + 0x0D;
    /// `SA_DisplayID`.
    pub const SA_DISPLAY_ID: u32 = SA + 0x12;
    /// `SA_ShowTitle`.
    pub const SA_SHOW_TITLE: u32 = SA + 0x16;
    /// `SA_Behind`.
    pub const SA_BEHIND: u32 = SA + 0x17;
    /// `SA_Quiet`.
    pub const SA_QUIET: u32 = SA + 0x18;
    /// `SA_Draggable`.
    pub const SA_DRAGGABLE: u32 = SA + 0x1E;
    /// `SA_Exclusive`.
    pub const SA_EXCLUSIVE: u32 = SA + 0x1F;
    /// `SA_Colors32`.
    pub const SA_COLORS32: u32 = SA + 0x23;
    /// `SA_Interleaved`: le righe dei piani una dopo l'altra, in una sola BitMap.
    pub const SA_INTERLEAVED: u32 = SA + 0x22;
    /// `CUSTOMSCREEN`.
    pub const CUSTOM_SCREEN: u32 = 0x000F;
    const WA: u32 = 0x8000_0000 + 99;
    /// `WA_Left`.
    pub const WA_LEFT: u32 = WA + 0x01;
    /// `WA_Top`.
    pub const WA_TOP: u32 = WA + 0x02;
    /// `WA_Width`.
    pub const WA_WIDTH: u32 = WA + 0x03;
    /// `WA_Height`.
    pub const WA_HEIGHT: u32 = WA + 0x04;
    /// `WA_IDCMP`.
    pub const WA_IDCMP: u32 = WA + 0x07;
    /// `WA_CustomScreen`.
    pub const WA_CUSTOM_SCREEN: u32 = WA + 0x0D;
    /// `WA_Backdrop`.
    pub const WA_BACKDROP: u32 = WA + 0x22;
    /// `WA_NoCareRefresh`.
    pub const WA_NO_CARE_REFRESH: u32 = WA + 0x24;
    /// `WA_Borderless`.
    pub const WA_BORDERLESS: u32 = WA + 0x25;
    /// `WA_Activate`.
    pub const WA_ACTIVATE: u32 = WA + 0x26;
    /// `WA_RMBTrap`.
    pub const WA_RMB_TRAP: u32 = WA + 0x27;
    /// `WA_SimpleRefresh`.
    pub const WA_SIMPLE_REFRESH: u32 = WA + 0x29;
    /// `WA_Pointer`.
    pub const WA_POINTER: u32 = WA + 0x34;
    const POINTERA: u32 = 0x8000_0000 + 0x39000;
    /// `POINTERA_BitMap`.
    pub const POINTERA_BIT_MAP: u32 = POINTERA + 0x01;
    /// `POINTERA_WordWidth`.
    pub const POINTERA_WORD_WIDTH: u32 = POINTERA + 0x04;
    /// `POINTERA_XResolution`.
    pub const POINTERA_X_RESOLUTION: u32 = POINTERA + 0x05;
    /// `POINTERXRESN_LORES`.
    pub const POINTERXRESN_LORES: u32 = 5;
    /// `IDCMP_RAWKEY`.
    pub const IDCMP_RAWKEY: u32 = 0x0400;
    /// `SB_SCREEN_BITMAP`: il buffer con la BitMap dello schermo.
    pub const SB_SCREEN_BITMAP: u32 = 1;

    /// intuition.library, aperta.
    #[derive(Clone, Copy, Debug)]
    pub struct Intuition(pub Ptr);

    impl Intuition {
        fn call(self, offset: i32, regs: &mut Regs) -> u32 {
            // SAFETY: la libreria è aperta per tutta la vita del valore; le funzioni qui sotto
            // passano i loro argomenti.
            unsafe { call(self.0, offset, regs) }
        }

        /// `OpenScreenTagList(NULL, tags)`: nulla se non si apre.
        ///
        /// # Safety
        ///
        /// `tags` finisce con [`TAG_DONE`] e i suoi puntatori sono validi.
        #[must_use]
        pub unsafe fn open_screen(self, tags: &[u32]) -> Ptr {
            let mut regs = Regs::default();
            regs.a[1] = reg(tags.as_ptr());
            self.call(-612, &mut regs) as Ptr
        }

        /// `CloseScreen(screen)`.
        ///
        /// # Safety
        ///
        /// `screen` è aperto, senza finestre.
        pub unsafe fn close_screen(self, screen: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            self.call(-66, &mut regs);
        }

        /// `OpenWindowTagList(NULL, tags)`: nulla se non si apre.
        ///
        /// # Safety
        ///
        /// `tags` finisce con [`TAG_DONE`] e i suoi puntatori sono validi.
        #[must_use]
        pub unsafe fn open_window(self, tags: &[u32]) -> Ptr {
            let mut regs = Regs::default();
            regs.a[1] = reg(tags.as_ptr());
            self.call(-606, &mut regs) as Ptr
        }

        /// `CloseWindow(window)`.
        ///
        /// # Safety
        ///
        /// `window` è aperta; i suoi messaggi hanno avuto risposta.
        pub unsafe fn close_window(self, window: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            self.call(-72, &mut regs);
        }

        /// `ScreenToFront(screen)`.
        ///
        /// # Safety
        ///
        /// `screen` è aperto.
        pub unsafe fn screen_to_front(self, screen: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            self.call(-252, &mut regs);
        }

        /// `SetPointer(window, data, height, width, x, y)`.
        ///
        /// # Safety
        ///
        /// `window` è aperta e `data` sta in Chip RAM per tutta la vita della finestra.
        pub unsafe fn set_pointer(self, window: Ptr, data: Ptr, height: u32, width: u32) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            regs.a[1] = reg(data);
            regs.d[0] = height;
            regs.d[1] = width;
            self.call(-270, &mut regs);
        }

        /// `ClearPointer(window)`.
        ///
        /// # Safety
        ///
        /// `window` è aperta.
        pub unsafe fn clear_pointer(self, window: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            self.call(-60, &mut regs);
        }

        /// `RethinkDisplay()`: ricostruisce le liste del copper di tutti gli schermi.
        pub fn rethink_display(self) {
            self.call(-390, &mut Regs::default());
        }

        /// `MakeScreen(screen)`: ricostruisce la lista del copper dello schermo.
        ///
        /// # Safety
        ///
        /// `screen` è aperto.
        pub unsafe fn make_screen(self, screen: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            self.call(-378, &mut regs);
        }

        /// `NewObjectA(NULL, class, tags)`: un oggetto BOOPSI di una classe pubblica, nulla se non
        /// si crea.
        ///
        /// # Safety
        ///
        /// `class` finisce con uno zero, `tags` con [`TAG_DONE`] e i suoi puntatori sono validi.
        #[must_use]
        pub unsafe fn new_object(self, class: &[u8], tags: &[u32]) -> Ptr {
            let mut regs = Regs::default();
            regs.a[1] = reg(class.as_ptr());
            regs.a[2] = reg(tags.as_ptr());
            self.call(-636, &mut regs) as Ptr
        }

        /// `DisposeObject(object)`.
        ///
        /// # Safety
        ///
        /// `object` viene da [`Intuition::new_object`] e non si usa più.
        pub unsafe fn dispose_object(self, object: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(object);
            self.call(-642, &mut regs);
        }
        /// `SetWindowPointerA(window, tags)`.
        ///
        /// # Safety
        ///
        /// `window` è aperta e `tags` finisce con [`TAG_DONE`].
        pub unsafe fn set_window_pointer(self, window: Ptr, tags: &[u32]) {
            let mut regs = Regs::default();
            regs.a[0] = reg(window);
            regs.a[1] = reg(tags.as_ptr());
            self.call(-816, &mut regs);
        }
        /// `AllocScreenBuffer(screen, NULL, flags)`: nulla se non c'è memoria.
        ///
        /// # Safety
        ///
        /// `screen` è aperto.
        pub unsafe fn alloc_screen_buffer(self, screen: Ptr, flags: u32) -> Ptr {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            regs.d[0] = flags;
            self.call(-768, &mut regs) as Ptr
        }

        /// `FreeScreenBuffer(screen, buffer)`.
        ///
        /// # Safety
        ///
        /// `buffer` viene da [`Intuition::alloc_screen_buffer`] e non è sullo schermo.
        pub unsafe fn free_screen_buffer(self, screen: Ptr, buffer: Ptr) {
            let mut regs = Regs::default();
            regs.a[0] = reg(screen);
            regs.a[1] = reg(buffer);
            self.call(-774, &mut regs);
        }
    }
}

/// dos.library.
pub mod dos {
    use super::{Ptr, Regs, call, reg};

    /// dos.library, aperta.
    #[derive(Clone, Copy, Debug)]
    pub struct Dos(pub Ptr);

    impl Dos {
        fn call(self, offset: i32, regs: &mut Regs) -> u32 {
            // SAFETY: la libreria è aperta per tutta la vita del valore; le funzioni qui sotto
            // passano i loro argomenti.
            unsafe { call(self.0, offset, regs) }
        }

        /// `PutStr(text)`: scrive sulla console, se c'è. `text` finisce con uno zero.
        pub fn put_str(self, text: &[u8]) {
            let mut regs = Regs::default();
            regs.d[1] = reg(text.as_ptr());
            self.call(-948, &mut regs);
        }

        /// `Open(name, MODE_OLDFILE)`: il file esistente `name`, che finisce con uno zero, come
        /// BPTR; zero se non c'è.
        #[must_use]
        pub fn open_old(self, name: &[u8]) -> u32 {
            const MODE_OLDFILE: u32 = 1005;
            let mut regs = Regs::default();
            regs.d[1] = reg(name.as_ptr());
            regs.d[2] = MODE_OLDFILE;
            self.call(-30, &mut regs)
        }

        /// `Close(file)`.
        ///
        /// # Safety
        ///
        /// `file` viene da [`Dos::open_old`], senza pacchetti in viaggio, e non si usa più.
        pub unsafe fn close(self, file: u32) {
            let mut regs = Regs::default();
            regs.d[1] = file;
            self.call(-36, &mut regs);
        }

        /// `DateStamp()`: giorni dal primo gennaio 1978, minuti del giorno, cinquantesimi del
        /// minuto.
        #[must_use]
        pub fn date_stamp(self) -> [u32; 3] {
            let mut stamp = [0_u32; 3];
            let mut regs = Regs::default();
            regs.d[1] = reg(stamp.as_mut_ptr());
            self.call(-192, &mut regs);
            stamp
        }
    }
}

/// lowlevel.library: il joystick.
pub mod lowlevel {
    use super::{Ptr, call4};

    /// Il fuoco, o il pulsante rosso del pad CD32.
    pub const BUTTON_RED: u32 = 1 << 22;
    /// Il pulsante blu del pad CD32.
    pub const BUTTON_BLUE: u32 = 1 << 23;
    /// Su.
    pub const JOY_UP: u32 = 1 << 3;
    /// Giù.
    pub const JOY_DOWN: u32 = 1 << 2;
    /// Sinistra.
    pub const JOY_LEFT: u32 = 1 << 1;
    /// Destra.
    pub const JOY_RIGHT: u32 = 1;
    /// Il tipo di controller: joystick o pad, non mouse.
    pub const TYPE_MASK: u32 = 0xF000_0000;
    /// Un pad CD32.
    pub const TYPE_GAME_CONTROLLER: u32 = 1 << 28;
    /// Un joystick.
    pub const TYPE_JOYSTICK: u32 = 3 << 28;

    /// lowlevel.library, aperta.
    #[derive(Clone, Copy, Debug)]
    pub struct LowLevel(pub Ptr);

    impl LowLevel {
        /// `ReadJoyPort(port)`.
        #[must_use]
        pub fn read_joy_port(self, port: u32) -> u32 {
            // SAFETY: la libreria è aperta per tutta la vita del valore; la porta va in d0.
            unsafe { call4(self.0, -30, [port, 0, 0, 0]) }
        }
    }
}

/// timer.device: l'EClock, per misurare i fotogrammi.
pub mod timer {
    use super::Ptr;

    unsafe extern "C" {
        fn hirahira_read_eclock(base: Ptr, value: *mut u32) -> u32;
    }

    /// `UNIT_ECLOCK`.
    pub const UNIT_ECLOCK: u32 = 2;

    /// La base di timer.device, aperto.
    #[derive(Clone, Copy, Debug)]
    pub struct Timer(pub Ptr);

    impl Timer {
        /// `ReadEClock(value)`: i 32 bit bassi dei tick dell'EClock e la loro frequenza. Bastano
        /// per misurare intervalli brevi con `wrapping_sub`: a 709 kHz girano ogni 100 minuti.
        #[must_use]
        pub fn read_e_clock(self) -> (u32, u32) {
            let mut value = [0_u32; 2];
            // SAFETY: il device è aperto per tutta la vita del valore; `value` è un EClockVal. La
            // funzione in `call.s` tocca solo d0, d1, a0 e a1, come una funzione C.
            let frequency = unsafe { hirahira_read_eclock(self.0, value.as_mut_ptr()) };
            (value[1], frequency)
        }
    }
}

/// La trappola uaelib e la porta di debug di WinUAE e Copperline: righe sulla console
/// dell'host, solo negli emulatori.
pub mod debug {
    use core::ptr;

    const UAELIB: *const u16 = 0x00F0_FF60 as *const u16;
    const ARGUMENT: *mut u32 = 0x00BF_FF00 as *mut u32;
    const FORMAT: *mut u32 = 0x00BF_FF04 as *mut u32;

    /// Vero in un emulatore con la trappola uaelib.
    #[must_use]
    pub fn in_emulator() -> bool {
        // SAFETY: $F0FF60 è nello spazio della ROM estesa, leggibile su ogni Amiga.
        let word = unsafe { ptr::read_volatile(UAELIB) };
        word == 0x4EB9 || word == 0xA00E
    }

    /// Stampa `format`, in stile printf con `%ld` e `%08lx`, con fino a quattro argomenti.
    /// Su un Amiga vero quegli indirizzi sono registri del CIA-B: non si scrive niente.
    pub fn print(format: &'static [u8], arguments: &[u32]) {
        if !in_emulator() {
            return;
        }
        // SAFETY: la porta di debug dell'emulatore; il formato finisce con uno zero.
        unsafe {
            for &argument in arguments {
                ptr::write_volatile(ARGUMENT, argument);
            }
            ptr::write_volatile(FORMAT, format.as_ptr() as u32);
        }
    }
}
