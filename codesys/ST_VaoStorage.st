(* Tín hiệu vào của máy kho tự động AS/RS. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_VaoStorage :
STRUCT
    bStart     : BOOL;  (* AXISSIM-ASR: Nút Chạy *)
    bStop      : BOOL;  (* AXISSIM-ASR: Nút Dừng *)
    bReset     : BOOL;  (* AXISSIM-ASR: Nút Xóa lỗi *)
    bEstopOk   : BOOL;  (* AXISSIM-ASR: Dừng khẩn cấp đã nhả *)
    bMachineOk : BOOL;  (* AXISSIM-ASR: Máy không va chạm *)
    bBoxAtStop : BOOL;  (* IO_Bang, DI 1: Thùng tại chặn *)
    bBoxOff    : BOOL;  (* IO_Bang, DI 2: Thùng đã ra *)
END_STRUCT
END_TYPE
