(* Chương trình tự động của máy pick and place: đầu gắp và trạm khay chạy song song.
   Khối này chỉ đọc cảm biến và ra lệnh vị trí, phần chạy trục nằm trong PLC_PICK.
   Trục 1: X, 2: Y, 3: Z (mm, Z dương là đi xuống). *)
FUNCTION_BLOCK FB_PickPlace
VAR_INPUT
    stVao       : ST_VaoPick;
    stCongThuc  : ST_CongThucPick;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* vị trí thực tế *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ hai module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaPick;
    stTrangThai : ST_TrangThaiPick;
    bChay       : BOOL;                     (* máy đang chạy; FALSE thì các trục phải dừng *)
    fDich       : ARRAY[1..3] OF LREAL;     (* vị trí mà trục phải tới khi bChay *)
END_VAR
VAR
    nLoi        : UINT;
    bDaBatDau   : BOOL;         (* đã Start từ lần làm mới gần nhất *)
    bLamMoi     : BOOL;         (* máy đã được dọn, Reset phải làm lại từ đầu *)
    nYen        : ARRAY[1..3] OF UINT;      (* số chu kỳ trục đứng yên *)
    bToi        : ARRAY[1..3] OF BOOL;      (* trục đứng yên tại đích *)
    i           : INT;

    bHut, bHaChan, bKep : BOOL; (* van, giữ nguyên khi dừng máy *)

    nDau        : UINT;         (* bước của đầu gắp *)
    fTgDau      : LREAL;
    fTgPhoi     : LREAL;        (* mắt thần thấy phôi được bao lâu *)
    bPhoiLoi    : BOOL;         (* phôi trên giác hút là phôi lỗi *)
    nOKe        : UINT;         (* ô mà phôi đang gắp sẽ vào *)
    nCot        : UINT;
    fOX, fOY    : LREAL;        (* vị trí của ô đó *)

    nKhay       : UINT;         (* bước của trạm khay *)
    fTgKhay     : LREAL;
    fTgThay     : LREAL;
    bKhayMoi    : BOOL;         (* chỗ đặt đã trống từ khay trước, khay tới là khay mới *)
    bXepXong    : BOOL;         (* khay đang ra được xếp đầy tại đây *)
    bDangRa     : BOOL;
    nSoO        : UINT;         (* số ô và số cột chốt theo từng khay *)
    nSoCot      : UINT;
    nDaDat      : UINT;

    nTot, nBo, nKhayXong : UINT;
END_VAR
VAR CONSTANT
    QUA_GIO     : LREAL := 10;      (* s *)
    QUA_GIO_HUT : LREAL := 2;       (* s *)
    SAI_SO      : LREAL := 0.5;     (* mm *)
    CHU_KY_YEN  : UINT := 3;
    TG_ON_DINH  : LREAL := 0.15;    (* s, phôi hoặc khay chạy sát vào chặn *)
    TG_NHA      : LREAL := 0.1;     (* s, phôi còn dính một lát sau khi tắt hút *)
    X_CUOI      : LREAL := 600;     (* mm, hành trình trục X *)
    Y_CUOI      : LREAL := 1000;    (* mm, hành trình trục Y *)
END_VAR
