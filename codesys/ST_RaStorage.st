(* Tín hiệu ra của máy kho tự động AS/RS. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_RaStorage :
STRUCT
    bBelt      : BOOL;  (* IO_Bang, DO 1: Băng tải *)
    bLampGreen : BOOL;  (* AXISSIM-ASR: Đèn xanh *)
    bLampRed   : BOOL;  (* AXISSIM-ASR: Đèn đỏ *)
END_STRUCT
END_TYPE
