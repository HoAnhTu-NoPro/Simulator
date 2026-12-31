(* Tín hiệu ra của máy wheel sorter phân loại. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaSorter :
STRUCT
    bFeedBelt   : BOOL;  (* IO_Nap, DO 1: Băng cấp *)
    bMeterBelt  : BOOL;  (* IO_Nap, DO 2: Băng tách *)
    bMainBelt   : BOOL;  (* IO_Nap, DO 3: Băng chính *)
    bScan       : BOOL;  (* IO_Nap, DO 4: Cho phép quét *)
    bWheels1    : BOOL;  (* IO_Tram1, DO 1: Bánh xe trạm 1 quay *)
    bWheels2    : BOOL;  (* IO_Tram2, DO 1: Bánh xe trạm 2 quay *)
    bWheels3    : BOOL;  (* IO_Tram3, DO 1: Bánh xe trạm 3 quay *)
    bLampLeft1  : BOOL;  (* IO_Tram1, DO 2: Đèn máng trái 1 đầy *)
    bLampRight1 : BOOL;  (* IO_Tram1, DO 3: Đèn máng phải 1 đầy *)
    bLampLeft2  : BOOL;  (* IO_Tram2, DO 2: Đèn máng trái 2 đầy *)
    bLampRight2 : BOOL;  (* IO_Tram2, DO 3: Đèn máng phải 2 đầy *)
    bLampLeft3  : BOOL;  (* IO_Tram3, DO 2: Đèn máng trái 3 đầy *)
    bLampRight3 : BOOL;  (* IO_Tram3, DO 3: Đèn máng phải 3 đầy *)
    bLampEnd    : BOOL;  (* IO_Tram3, DO 4: Đèn cuối băng đầy *)
    bLampGreen  : BOOL;  (* AXISSIM-WSR: Đèn xanh *)
    bLampRed    : BOOL;  (* AXISSIM-WSR: Đèn đỏ *)
END_STRUCT
END_TYPE
