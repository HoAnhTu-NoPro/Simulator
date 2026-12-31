(* Tín hiệu ra của máy quấn màng pallet. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaWrapper :
STRUCT
    bInfeedRun  : BOOL;  (* IO_BangTai, DO 1: Băng vào chạy *)
    bTableRun   : BOOL;  (* IO_BanXoay, DO 1: Con lăn bàn xoay chạy *)
    bOutfeedRun : BOOL;  (* IO_BangTai, DO 2: Băng ra chạy *)
    bClampOpen  : BOOL;  (* IO_BanXoay, DO 2: Mở kẹp màng *)
    bWireHeat   : BOOL;  (* IO_BanXoay, DO 3: Đốt nóng dây cắt *)
    bCutter     : BOOL;  (* IO_BanXoay, DO 4: Vươn tay cắt *)
    bWiper      : BOOL;  (* IO_BanXoay, DO 5: Vươn tay gạt *)
    bFilmFeed   : BOOL;  (* IO_CotMang, DO 1: Bộ kéo giãn màng chạy *)
    bLampGreen  : BOOL;  (* AXISSIM-WRP: Đèn xanh *)
    bLampRed    : BOOL;  (* AXISSIM-WRP: Đèn đỏ *)
END_STRUCT
END_TYPE
