(* Chương trình tự động của kho AS/RS. Trục 1: X dọc lối đi, trục 2: Z nâng hạ, trục 3: càng (mm, dương là
   thò vào dãy kệ cao). Khối tự giữ sơ đồ kho: ô 1 đến 60 ở kệ cao (10 cột, 6 tầng), ô 61 đến 76 ở kệ thấp
   (cột 3 đến 10, 2 tầng). Mắt thần trên bàn nâng đối chiếu sơ đồ với thực tế ở mỗi ô.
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
    bCau        : BOOL;         (* cẩu làm việc trong chu kỳ này *)
    bBang       : BOOL;         (* băng tải được phép chạy *)
    bVuaChay    : BOOL;         (* vừa bấm Start trong chu kỳ này *)
    nYen        : ARRAY[1..3] OF UINT;      (* số chu kỳ trục đứng yên *)
    bToi        : ARRAY[1..3] OF BOOL;      (* trục đứng yên tại đích *)
    i           : INT;

    (* Cẩu *)
    nBuoc       : UINT;
    fTg         : LREAL;        (* s từ khi cả ba trục đứng yên *)
    nLenh       : UINT;         (* 0 không, 1 nhập, 2 xuất, 3 nhập rồi xuất, 4 đưa thùng lạ ra, 5 kiểm tra *)
    bTaiCho     : BOOL;         (* X và Z đứng tại đích *)
    bDaNhin     : BOOL;         (* đã đứng đủ lâu để tin mắt thần *)
    bMat        : BOOL;         (* mắt thần nhìn vào ô đang làm *)
    nSai        : UINT;         (* lỗi nếu cảm biến không báo kịp *)
    nNham       : UINT;         (* chỗ sẽ tới: 0 đứng yên, 1 dưới thùng cần lấy, 2 trên ô cần đặt, 3 dưới thùng vừa đặt *)
    bTimO       : BOOL;         (* phải tìm ô trống *)
    nTu         : INT;          (* ô lấy thùng, 0 là băng nhập *)
    nDen        : INT;          (* ô đặt thùng, 0 là băng xuất *)
    nHang       : UINT;         (* loại thùng trên càng: 0 không có, 1 đến 3, 4 là thùng lạ *)
    nSoHang     : UDINT;        (* số thứ tự nhập của nó *)
    fDay        : LREAL;        (* Z đáy thùng ở chỗ đang làm, giữ nguyên tới chuyến sau *)
    fTam        : LREAL;        (* đích của càng ở chỗ đang làm *)
    bDaThu      : BOOL;         (* đã thử mắt thần từ khi có nghi ngờ *)
    nVe         : UINT;         (* bước trở lại sau khi thử mắt thần *)
    bVuaCat     : BOOL;         (* chuyến trước cất thùng, chuyến này nên lấy ra *)

    (* Sơ đồ kho *)
    aLoai       : ARRAY[1..76] OF UINT;     (* loại thùng trong ô, 0 là trống *)
    aSo         : ARRAY[1..76] OF UDINT;    (* số thứ tự nhập *)
    aDem        : ARRAY[1..4] OF UINT;      (* số thùng từng loại trong kho *)
    nSoMoi      : UDINT := 1;
    nTon        : UINT;
    bNhieu      : ARRAY[1..4] OF BOOL;      (* loại này đang nhiều hơn mức giữ lại *)
    bDay        : BOOL;                     (* hết ô trống *)
    nXuat       : INT;                      (* ô phải xuất, 0 là không có *)
    nO, nCot, nTang : INT;
    fPhia       : LREAL;
    fX, fZ, fGan, fNhat : LREAL;

    (* Băng nhập *)
    nBuocNhap   : UINT;
    fTgNhap, fThay : LREAL;
    nMa         : UINT;         (* loại hàng đọc được ở điểm lấy *)
    bRoi        : BOOL;         (* thùng đã rời đoạn băng đầu *)

    (* Băng xuất *)
    nBuocXuat   : UINT;
    fTgXuat, fTgCuoi : LREAL;
    bQua        : BOOL;         (* thùng đã tới đoạn băng sau *)
    bDangDat    : BOOL;         (* cẩu đang đặt thùng ở đó *)

    nDaCat, nDaXuat, nKep, nTraRa, nLech : UINT;
END_VAR
VAR CONSTANT
    SAI_SO      : LREAL := 0.5;     (* mm *)
    CHU_KY_YEN  : UINT := 3;
    QUA_GIO     : LREAL := 5;       (* s, trục đứng yên mà chưa tới đích *)
    CHO_CB      : LREAL := 1;       (* s, chờ cảm biến trả lời *)
    CHO_NHIN    : LREAL := 0.08;
    CHO_CHAN    : LREAL := 0.15;    (* s, thùng chạy sát vào chặn *)
    GIO_NHAP    : LREAL := 8;
    GIO_XUAT    : LREAL := 6;
    GIO_DAY     : LREAL := 60;
    GIO_CUOI    : LREAL := 10;      (* s, đoạn băng cuối chạy thêm *)
    SO_O        : UINT := 76;
    LA          : UINT := 4;        (* thùng không rõ loại *)
    HA_DUOI     : LREAL := 25;      (* mm, càng chui dưới đáy thùng *)
    NANG_LEN    : LREAL := 30;      (* mm, càng nâng thùng khỏi ô *)
    X_CUOI      : LREAL := 4750;
    Z_CUOI      : LREAL := 2200;
    X_THU       : LREAL := -400;    (* chỗ thử mắt thần: thấp có tấm thử, cao thì trống *)
    Z_THU       : LREAL := 0;
    Z_TRONG     : LREAL := 150;
END_VAR
