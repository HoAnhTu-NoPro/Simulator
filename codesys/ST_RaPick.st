(* Tín hiệu ra của máy pick and place. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaPick :
STRUCT
    bInfeedBelt    : BOOL;  (* IO_Gap, DO 1: Băng cấp phôi *)
    bVacuum        : BOOL;  (* IO_Gap, DO 2: Hút chân không *)
    bTrayBelt      : BOOL;  (* IO_Khay, DO 1: Băng khay *)
    bStopperDown   : BOOL;  (* IO_Khay, DO 2: Hạ chặn khay *)
    bClampClose    : BOOL;  (* IO_Khay, DO 3: Kẹp khay *)
    bLampGreen     : BOOL;  (* AXISSIM-PNP: Đèn xanh *)
    bLampRed       : BOOL;  (* AXISSIM-PNP: Đèn đỏ *)
END_STRUCT
END_TYPE
