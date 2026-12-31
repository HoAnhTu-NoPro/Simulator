(* Chương trình tự động của cưa bay cắt ống.
   Trục 1: bàn cưa dọc theo ống (mm). Trục 2: lưỡi cưa, dương là đi xuống (mm).
   Trục 3: mắt đo chiều dài (mm).
   Ống ra liên tục không dừng. Bánh đo cho biết ống đã đi bao xa, mắt đo sửa lại vị trí
   đầu ống ngay trước mỗi nhát cắt. Bàn cưa xuất phát đúng lúc để khi hai bên cùng tốc độ,
   lưỡi cưa cách đầu ống đúng một chiều dài cắt. Lệnh tới trục muộn bao lâu được đo bằng
   một lần chạy thử, rồi sửa dần theo từng nhát cắt.
   Khối này chỉ đọc cảm biến và ra lệnh vị trí, phần chạy trục nằm trong PLC_SAW. *)
FUNCTION_BLOCK FB_Saw
VAR_INPUT
    stVao       : ST_VaoSaw;
    stCongThuc  : ST_CongThucSaw;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* vị trí thực tế *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ các module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaSaw;
    stTrangThai : ST_TrangThaiSaw;
    bChay       : BOOL;                     (* máy đang chạy; FALSE thì các trục phải dừng *)
    fDich       : ARRAY[1..3] OF LREAL;     (* vị trí mà trục phải tới khi bChay *)
    fTocDo      : ARRAY[1..3] OF LREAL;
    fGiaToc     : ARRAY[1..3] OF LREAL;
END_VAR
VAR
    (* chung *)
    nLoi        : UINT;
    bDaBatDau   : BOOL;         (* đã Start từ lần làm mới gần nhất *)
    bLamMoi     : BOOL;         (* máy đã được dọn, Reset phải làm lại từ đầu *)
    nYen        : ARRAY[1..3] OF UINT;      (* số chu kỳ trục đứng yên *)
    bToi        : ARRAY[1..3] OF BOOL;      (* trục đứng yên tại đích *)
    bNutDung    : BOOL;
    bPhaiXong   : BOOL;         (* đang cắt hoặc sắp cắt, chưa được dừng *)
    bChoDung    : BOOL;         (* đã bấm Dừng, cắt xong thì dừng *)
    bTinhLai    : BOOL;
    i           : INT;

    (* kế hoạch, tính từ công thức *)
    fTocTuyen, fGiaTocTuyen : LREAL;
    fDai        : LREAL;        (* chiều dài cắt *)
    fDuongKinh  : LREAL;
    fCham       : LREAL;        (* lưỡi cưa bắt đầu chạm ống *)
    fAn         : LREAL;        (* tốc độ ăn *)
    fTgCung     : LREAL;        (* thời gian bàn cưa chạy cùng ống *)
    fXMat       : LREAL;        (* chỗ của mắt đo *)
    fDungTruoc  : LREAL;        (* đầu ống chưa quá đây thì được dừng ngay *)
    fHanh, fDoc, fNhanh, fCan, fVe, fChuKy : LREAL;

    (* ống *)
    bCoXung, bXung : BOOL;
    fBanh       : LREAL;        (* quãng đường của ống theo ước lượng *)
    fMoc        : LREAL;        (* và tại xung gần nhất *)
    fTgXung     : LREAL;
    fTocOng     : LREAL;
    fTgTuyen    : LREAL;        (* tuyến đã chạy bao lâu *)
    fLech       : LREAL;        (* đầu ống nằm tại fLech + fBanh *)
    bBiet       : BOOL;         (* biết chắc vị trí đầu ống *)
    fSai, fDauOng, fCuaSo : LREAL;
    fSuaXung    : LREAL;        (* cộng vào quãng đường một xung, tìm ra nhờ so bánh đo với mắt đo *)
    bDaSuaXung  : BOOL;
    bLienTuc    : BOOL;         (* tuyến không dừng từ nhát cắt trước *)
    fXCat       : LREAL;        (* đầu ống ngay sau nhát cắt *)
    fThem, fTyLe, fTrongSo : LREAL;

    (* bàn cưa *)
    bTuyen, bKep : BOOL;
    nBuoc       : UINT;
    fTg         : LREAL;
    fXCu, fTocBan : LREAL;
    bDaDoTre    : BOOL;
    fTre        : LREAL;        (* độ trễ đo được, s *)
    fHocTre     : LREAL;        (* phần sửa thêm từ các nhát cắt, s *)
    fBuTre      : LREAL;
    fConLai     : LREAL;        (* ống còn phải đi bao xa thì bàn cưa xuất phát *)
    fKhoiDong   : LREAL;        (* quãng tăng tốc *)
    fSanSang    : LREAL;
    bDungLuc    : BOOL;
    fGiaTocChay : LREAL;
    fCuoi       : LREAL;        (* điểm dừng của bàn cưa *)
    fCat        : LREAL;        (* chiều dài đo khi kẹp *)
    bDut        : BOOL;         (* lưỡi đã qua hết ống *)
    bDaKiemTra  : BOOL;
    bCatXong    : BOOL;
    fCatCuoi    : LREAL;

    (* mắt đo *)
    nBuocMat    : UINT;
    fDatMat     : LREAL;

    (* bàn ra *)
    bBanLan     : BOOL;
    nBuocRa     : UINT;
    fTgRa, fTgThay, fTgLan : LREAL;
    bTot        : BOOL;
    bLatTot, bLatLoai : BOOL;
    nTrenBan    : UINT;         (* số đoạn ống trên bàn ra *)
    nQuaMat     : UINT;         (* số đoạn đã tới mắt trước bàn lật mà chưa được lật *)
    bMatLat     : BOOL;
    nLoaiLien   : UINT;         (* số ống loại liền nhau *)

    (* bó ống *)
    nBuocBo     : UINT;
    fTgBo       : LREAL;
    bDu, bDuBo  : BOOL;
    nTrongBo    : UINT;

    nTot, nLoai, nBo : UINT;
END_VAR
VAR CONSTANT
    SAI_SO      : LREAL := 0.5;     (* mm *)
    CHU_KY_YEN  : UINT := 3;
    QUA_GIO     : LREAL := 8;       (* s *)
    (* kích thước máy, mm *)
    HANH_TRINH  : LREAL := 1000;
    MUI_BAN     : LREAL := 250;     (* mũi bàn cưa ở trước lưỡi cưa *)
    MAT_KHONG   : LREAL := 300;     (* chỗ của mắt đo khi trục 3 ở 0 *)
    MAT_CUA     : LREAL := -320;    (* mắt báo ống tới bàn cưa *)
    MOT_XUNG    : LREAL := 10;
    MACH_CUA    : LREAL := 3;       (* bề rộng mạch cưa *)
    KHE_LUOI    : LREAL := 175;     (* từ răng cưa thấp nhất tới đáy ống khi lưỡi ở trên *)
    QUA_ONG     : LREAL := 185;     (* từ đây lưỡi đã qua hết ống *)
    BAN_LAT     : LREAL := 2150;
    CUOI_BAN    : LREAL := 3750;
    MAT_LAT     : LREAL := 1850;
    TUYEN_DOI   : LREAL := 4;       (* mm/s2, tuyến đổi tốc độ chậm như vậy *)
    (* lưỡi cưa *)
    TOC_LUOI    : LREAL := 600;
    GIA_TOC_LUOI : LREAL := 6000;
    DAY_CAT     : LREAL := 190;     (* điểm thấp nhất *)
    GAN         : LREAL := 8;       (* chờ phía trên ống *)
    TOC_MAT     : LREAL := 500;
    GIA_TOC_MAT : LREAL := 2500;
    CHO_CAT     : LREAL := 0.6;     (* s, các lần chờ trong một nhát cắt *)
    CHAY_THU    : LREAL := 20;
    TUOI        : LREAL := 1.5;     (* chu kỳ: cảm biến đổi trạng thái trung bình nửa chu kỳ trước khi được đọc,
                                       và cũ hơn vị trí trục một chu kỳ *)
    HE_SO_DAU   : LREAL := 0.6;     (* trọng số của một xung cho vị trí ống khi tốc độ đang đổi *)
    HE_SO_VT    : LREAL := 0.15;    (* và khi tốc độ đã đều, rồi trọng số cho tốc độ *)
    HE_SO_TOC   : LREAL := 0.012;
END_VAR
