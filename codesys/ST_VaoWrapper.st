(* Tín hiệu vào của máy quấn màng pallet. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_VaoWrapper :
STRUCT
    bStart     : BOOL;  (* AXISSIM-WRP: Nút Chạy *)
    bStop      : BOOL;  (* AXISSIM-WRP: Nút Dừng *)
    bReset     : BOOL;  (* AXISSIM-WRP: Nút Xóa lỗi *)
    bEstopOk   : BOOL;  (* AXISSIM-WRP: Dừng khẩn cấp đã nhả *)
    bMachineOk : BOOL;  (* AXISSIM-WRP: Máy không va chạm *)
    bBoxAtStop : BOOL;  (* IO_Bang, DI 1: Thùng tại chặn *)
    bBoxOff    : BOOL;  (* IO_Bang, DI 2: Thùng đã ra *)
END_STRUCT
END_TYPE
