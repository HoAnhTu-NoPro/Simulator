(* Chương trình tự động của palletizer: bốn trạm chạy song song (xoay bao, xếp hàng và đẩy,
   thả lớp, pallet) và phần cấp pallet rỗng. Khối này chỉ đọc cảm biến và ra lệnh vị trí,
   phần chạy trục nằm trong PLC_PALLET. Trục 1: xoay (độ), 2: đẩy (mm), 3: nâng (mm). *)
FUNCTION_BLOCK FB_Palletizer
VAR_INPUT
    stVao       : ST_VaoPallet;
    stCongThuc  : ST_CongThucPallet;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* vị trí thực tế *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ ba module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaPallet;
    stTrangThai : ST_TrangThaiPallet;
    bChay       : BOOL;                     (* máy đang chạy; FALSE thì các trục phải dừng *)
    fDich       : ARRAY[1..3] OF LREAL;     (* vị trí mà trục phải tới khi bChay *)
END_VAR
VAR
    nLoi        : UINT;
    bDaBatDau   : BOOL;         (* đã Start từ lần làm mới gần nhất *)
    bLamMoi     : BOOL;         (* máy đã được dọn, Reset phải làm lại từ đầu *)
    bEpCu, bHangCu : BOOL;      (* trạng thái trước của hai mắt thần, để bắt sườn xuống *)
    nYen        : ARRAY[1..3] OF UINT;      (* số chu kỳ trục đứng yên *)
    i           : INT;

    bKep, bHaDay, bEpVuong, bNen, bMoCua : BOOL;    (* xi lanh, giữ nguyên khi dừng máy *)

    bTrongVung  : BOOL;         (* có bao giữa cuối băng ép và băng xếp hàng *)
    nXoay       : UINT;
    fTgXoay     : LREAL;
    nBaoCan     : UINT;         (* số bao của hàng đang gom *)
    bHangXoay   : BOOL;         (* hàng đang gom có xoay bao *)
    bBaoXoay    : BOOL;         (* bao tại kẹp có phải xoay *)

    nHangDay    : UINT;
    fTgHang     : LREAL;
    nBao        : UINT;
    nHangSo     : UINT;         (* hàng 0 hoặc 1 của lớp đang gom *)
    nLopSo      : UINT;
    nLopKe      : UINT;         (* lớp kế tiếp, chốt sớm vì bao của nó có thể đang tới *)
    nLopDat     : UINT;         (* số lớp của pallet mà các hàng đang gom thuộc về *)
    fTgDay      : LREAL;        (* hàng đã đủ bao được bao lâu *)
    fTgQua      : LREAL;        (* bao gần nhất đi qua mắt thần mất bao lâu *)

    nThaLop     : UINT;
    fTgLop      : LREAL;
    nHang       : UINT;         (* hàng trên cửa lớp *)
    nLop        : UINT;         (* lớp trên pallet *)

    nPal        : UINT;
    fTgPal      : LREAL;
    bDangRa     : BOOL;
    nPalXong    : UINT;
    nSoLop      : UINT;         (* công thức của pallet hiện tại *)
    fCaoBao     : LREAL;
    fHaThem     : LREAL;        (* hạ thêm khi bao dày hơn công thức *)
    fNhan       : LREAL;        (* vị trí bàn nâng để nhận lớp kế tiếp *)

    nCap        : UINT;         (* 0 chờ, 1 nhả pallet, 2 chạy băng *)
    fTgCap      : LREAL;
    bBangEp, bVaoBan : BOOL;
END_VAR
VAR CONSTANT
    QUA_GIO     : LREAL := 10;      (* s *)
    SAI_SO      : LREAL := 0.5;     (* mm hoặc độ *)
    CHU_KY_YEN  : UINT := 3;
    TG_NHA      : LREAL := 0.2;     (* s *)
    TG_ON_DINH  : LREAL := 0.2;     (* s *)
    DAI_BAO     : LREAL := 600;     (* mm *)
    RONG_BAO    : LREAL := 400;     (* mm *)
    SAU_LOP     : LREAL := 1000;    (* mm, bề sâu một lớp *)
    DAY_CUOI    : LREAL := 900;     (* mm, vị trí trục đẩy tại mép gần của lớp *)
    NANG_CUOI   : LREAL := 1900;    (* mm, từ bàn nâng ở vị trí 0 tới mặt dưới cửa lớp *)
    CAO_PALLET  : LREAL := 150;     (* mm *)
    KHE_HO      : LREAL := 20;      (* mm *)
END_VAR
