(* Tín hiệu ra của máy chiết rót đóng nắp. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaFiller :
STRUCT
    bFillBelt  : BOOL;  (* IO_Rot, DO 1: Băng rót *)
    bGateIn    : BOOL;  (* IO_Rot, DO 2: Mở chặn vào *)
    bGateOut   : BOOL;  (* IO_Rot, DO 3: Mở chặn ra *)
    bSuction   : BOOL;  (* IO_Bom, DO 1: Mở van hút *)
    bOutlet    : BOOL;  (* IO_Bom, DO 2: Mở van rót *)
    bTankFill  : BOOL;  (* IO_Bom, DO 3: Mở van cấp nước *)
    bLineBelt  : BOOL;  (* IO_Nap, DO 1: Băng đóng nắp *)
    bCapIn     : BOOL;  (* IO_Nap, DO 2: Mở chặn trước *)
    bCapOut    : BOOL;  (* IO_Nap, DO 3: Mở chặn sau *)
    bClamp     : BOOL;  (* IO_Nap, DO 4: Kẹp chai *)
    bSpin      : BOOL;  (* IO_Nap, DO 5: Động cơ siết *)
    bCheckOut  : BOOL;  (* IO_Kiem, DO 1: Mở chặn trạm kiểm *)
    bPusher    : BOOL;  (* IO_Kiem, DO 2: Tay gạt chai lỗi *)
    bLampGreen : BOOL;  (* AXISSIM-FIL: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-FIL: Đèn đỏ *)
END_STRUCT
END_TYPE
