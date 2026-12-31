(* Tín hiệu ra của máy wheel sorter phân loại. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaSorter :
STRUCT
    bBelt      : BOOL;  (* IO_Bang, DO 1: Băng tải *)
    bLampGreen : BOOL;  (* AXISSIM-WSR: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-WSR: Đèn đỏ *)
END_STRUCT
END_TYPE
