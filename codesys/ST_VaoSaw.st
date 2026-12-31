(* Tín hiệu vào của máy cưa bay cắt ống. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_VaoSaw :
STRUCT
    bStart     : BOOL;  (* AXISSIM-SAW: Nút Chạy *)
    bStop      : BOOL;  (* AXISSIM-SAW: Nút Dừng *)
    bReset     : BOOL;  (* AXISSIM-SAW: Nút Xóa lỗi *)
    bEstopOk   : BOOL;  (* AXISSIM-SAW: Dừng khẩn cấp đã nhả *)
    bMachineOk : BOOL;  (* AXISSIM-SAW: Máy không va chạm *)
    bBoxAtStop : BOOL;  (* IO_Bang, DI 1: Thùng tại chặn *)
    bBoxOff    : BOOL;  (* IO_Bang, DI 2: Thùng đã ra *)
END_STRUCT
END_TYPE
