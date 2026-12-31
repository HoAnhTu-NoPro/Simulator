(* Chương trình tự động của máy ví dụ. Trục 1: đẩy (mm).
   Khối này chỉ đọc cảm biến và ra lệnh vị trí, phần chạy trục nằm trong PLC_STORAGE. *)
FUNCTION_BLOCK FB_Storage
VAR_INPUT
    stVao       : ST_VaoStorage;
    stCongThuc  : ST_CongThucStorage;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* vị trí thực tế *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ các module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaStorage;
    stTrangThai : ST_TrangThaiStorage;
    bChay       : BOOL;                     (* máy đang chạy; FALSE thì các trục phải dừng *)
    fDich       : ARRAY[1..3] OF LREAL;     (* vị trí mà trục phải tới khi bChay *)
    fTocDo      : ARRAY[1..3] OF LREAL;
    fGiaToc     : ARRAY[1..3] OF LREAL;
END_VAR
VAR
    nLoi        : UINT;
    bDaBatDau   : BOOL;         (* đã Start từ lần làm mới gần nhất *)
    bLamMoi     : BOOL;         (* máy đã được dọn, Reset phải làm lại từ đầu *)
    nYen        : ARRAY[1..3] OF UINT;      (* số chu kỳ trục đứng yên *)
    bToi        : ARRAY[1..3] OF BOOL;      (* trục đứng yên tại đích *)
    i           : INT;

    nBuoc       : UINT;
    fTg         : LREAL;
    bBang       : BOOL;
    nDaDay, nCho : UINT;
END_VAR
VAR CONSTANT
    QUA_GIO     : LREAL := 10;      (* s *)
    SAI_SO      : LREAL := 0.5;     (* mm hoặc độ *)
    CHU_KY_YEN  : UINT := 3;
END_VAR
