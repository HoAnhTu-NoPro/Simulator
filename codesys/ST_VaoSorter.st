(* Tín hiệu vào của máy wheel sorter phân loại. Mỗi biến gán vào một kênh của tủ điều khiển hoặc của module I/O tại trạm. *)
TYPE ST_VaoSorter :
STRUCT
    bStart     : BOOL;  (* AXISSIM-WSR: Nút Chạy *)
    bStop      : BOOL;  (* AXISSIM-WSR: Nút Dừng *)
    bReset     : BOOL;  (* AXISSIM-WSR: Nút Xóa lỗi *)
    bEstopOk   : BOOL;  (* AXISSIM-WSR: Dừng khẩn cấp đã nhả *)
    bMachineOk : BOOL;  (* AXISSIM-WSR: Máy không va chạm *)
    bBoxAtStop : BOOL;  (* IO_Bang, DI 1: Thùng tại chặn *)
    bBoxOff    : BOOL;  (* IO_Bang, DI 2: Thùng đã ra *)
END_STRUCT
END_TYPE
