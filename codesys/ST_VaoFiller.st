(* Tín hiệu vào của máy chiết rót đóng nắp. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_VaoFiller :
STRUCT
    bStart     : BOOL;  (* AXISSIM-FIL: Nút Chạy *)
    bStop      : BOOL;  (* AXISSIM-FIL: Nút Dừng *)
    bReset     : BOOL;  (* AXISSIM-FIL: Nút Xóa lỗi *)
    bEstopOk   : BOOL;  (* AXISSIM-FIL: Dừng khẩn cấp đã nhả *)
    bMachineOk : BOOL;  (* AXISSIM-FIL: Máy không va chạm *)
    bBoxAtStop : BOOL;  (* IO_Bang, DI 1: Thùng tại chặn *)
    bBoxOff    : BOOL;  (* IO_Bang, DI 2: Thùng đã ra *)
END_STRUCT
END_TYPE
