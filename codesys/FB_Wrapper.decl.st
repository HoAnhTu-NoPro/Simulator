(* Chương trình tự động của máy quấn màng pallet. Trục 1: bàn xoay (độ), trục 2: nâng màng (mm),
   trục 3: tấm ép (mm, dương là đi xuống). Ba trạm: băng vào, bàn xoay và quấn màng, băng ra.
   Khối này chỉ đọc cảm biến và ra lệnh vị trí, phần chạy trục nằm trong PLC_WRAPPER. *)
FUNCTION_BLOCK FB_Wrapper
VAR_INPUT
    stVao       : ST_VaoWrapper;
    stCongThuc  : ST_CongThucWrapper;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* vị trí thực tế *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ các module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaWrapper;
    stTrangThai : ST_TrangThaiWrapper;
    bChay       : BOOL;                     (* máy đang chạy; FALSE thì các trục phải dừng *)
    fDich       : ARRAY[1..3] OF LREAL;     (* vị trí mà trục phải tới khi bChay *)
    fTocDo      : ARRAY[1..3] OF LREAL;
    fGiaToc     : ARRAY[1..3] OF LREAL;
END_VAR
VAR
    nLoi        : UINT;
    nLoiMoi     : UINT;         (* lỗi đầu tiên của chu kỳ này *)
    bDaBatDau   : BOOL;         (* đã Start từ lần làm mới gần nhất *)
    bLamMoi     : BOOL;         (* máy đã được dọn, Reset phải làm lại từ đầu *)
    nYen        : ARRAY[1..3] OF UINT;      (* số chu kỳ trục đứng yên *)
    bToi        : ARRAY[1..3] OF BOOL;      (* trục đứng yên tại đích *)
    i           : INT;

    (* Van khí giữ nguyên trạng thái khi máy dừng *)
    bMoKep, bCat, bGat : BOOL;

    (* Băng vào *)
    nBang       : UINT;
    fTgBang     : LREAL;

    (* Bàn xoay và quấn màng *)
    nBuoc, nBuocCu : UINT;
    nHan        : UINT;         (* mã lỗi khi bước này quá giờ *)
    fTg         : LREAL;
    fTgNang     : LREAL;        (* thời gian cụm màng đứng yên ở bước phải chạy *)
    fChieu      : LREAL;        (* 1 hoặc -1: chiều quay của pallet này *)
    fGocPallet  : LREAL;        (* góc lúc bắt đầu quấn pallet *)
    fGocBuoc    : LREAL;        (* góc lúc bắt đầu bước *)
    fGocChay    : LREAL;        (* góc lúc bàn xoay bắt đầu chạy *)
    fCaoTai     : LREAL;
    fChan       : LREAL;
    fDinh       : LREAL;
    fCho        : LREAL;        (* chỗ cụm màng chờ khi bàn xoay chưa đủ tốc độ *)
    fQuanLai    : LREAL;        (* cao độ quấn lại sau khi đứt màng *)
    nBuocSau    : UINT;         (* bước đi tiếp sau khi quấn lại *)
    bTuKep      : BOOL;         (* màng còn nhờ kẹp giữ *)
    bThayDinh   : BOOL;
    bCuoi       : BOOL;         (* bàn xoay đã có đích cuối *)
    bDaRa       : BOOL;         (* pallet đã ra tới khe *)
    fTocQuay, fDaChay, fBuocMang, fTocNang, fMat, fVong, fCon, fTam : LREAL;
    bDeu        : BOOL;         (* bàn xoay đã đủ tốc độ *)

    (* Băng ra *)
    nBangRa     : UINT;
    fTgRa       : LREAL;
    nHongLien   : UINT;

    nDat, nKhongDat, nDut, nVong : UINT;
END_VAR
VAR CONSTANT
    QUA_GIO     : LREAL := 10;      (* s *)
    ON_DINH     : LREAL := 0.4;
    CHO_NAM_GON : LREAL := 1.5;
    CHO_XY_LANH : LREAL := 5;
    SAI_SO      : LREAL := 0.5;     (* mm hoặc độ *)
    CHU_KY_YEN  : UINT := 3;
    GOC_CUOI    : LREAL := 19800;   (* góc nhận cuối cùng, 55 vòng *)
    TOC_VE      : LREAL := 60;
    TOC_VE_CHAM : LREAL := 15;
    GIA_TOC_VE  : LREAL := 60;
    GIA_TOC_NANG : LREAL := 1000;
    KHO_MANG    : LREAL := 500;     (* bề rộng màng *)
    MAT_CAO     : LREAL := 550;     (* mắt thần cao hơn mép dưới của màng *)
    CUOI_NANG   : LREAL := 1800;
    EP_CAO      : LREAL := 2250;    (* mặt dưới tấm ép khi trục 3 ở 0 *)
    EP_CUOI     : LREAL := 1900;
    EP_GAN      : LREAL := 250;     (* mắt thần tấm ép thấy tải từ khoảng này *)
    EP_CHAM     : LREAL := 5;
    EP_THEM     : LREAL := 10;
    EP_DU       : LREAL := 30;
    SAI_DINH    : LREAL := 40;
    VONG_KEP    : LREAL := 1.25;    (* sau số vòng này thì mở kẹp *)
    VONG_KEP_MAX : LREAL := 2.5;
    VONG_DU     : LREAL := 5;
    HONG_LIEN   : UINT := 3;
END_VAR
