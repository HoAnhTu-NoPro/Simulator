(* Chương trình tự động của máy chiết rót đóng nắp: trạm rót, bơm, trạm đóng nắp và trạm kiểm tra chạy song song.
   Khối này chỉ đọc cảm biến và ra lệnh vị trí, phần chạy trục nằm trong PLC_FILLER.
   Trục 1: pít tông bơm (mm, 0 là hết nước), 2: vòi rót, 3: đầu siết (mm, dương là đi xuống). *)
FUNCTION_BLOCK FB_Filler
VAR_INPUT
    stVao       : ST_VaoFiller;
    stCongThuc  : ST_CongThucFiller;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* vị trí thực tế *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ các module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaFiller;
    stTrangThai : ST_TrangThaiFiller;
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
    fCaoChai    : LREAL;        (* chiều cao của các chai đang ở trong máy *)

    (* Van, giữ nguyên khi dừng máy *)
    bChanVao, bChanRa, bVanHut, bVanRot, bChanTruoc, bChanSau, bKep, bChanKiem, bGat, bCapNuoc : BOOL;

    nRot        : UINT;         (* bước của trạm rót *)
    fTgRot      : LREAL;
    fTgDu       : LREAL;        (* đủ 4 chai được bao lâu *)
    fTgTrong    : LREAL;        (* dưới vòi trống được bao lâu *)
    fTgDo       : LREAL;        (* băng chạy bao lâu mà chỉ thấy thân chai, không thấy cổ chai *)
    fTgXep      : LREAL;        (* chai xếp hàng đứng yên được bao lâu mà vẫn thiếu chai dưới vòi *)
    fTgCho      : LREAL;        (* băng sau còn chỗ được bao lâu *)
    bDuMe       : BOOL;         (* mẻ này được rót đủ *)
    bDaRot      : BOOL;         (* mẻ này đã có nước *)
    bTacVoi     : BOOL;
    fTiLe       : LREAL;        (* quãng đường của vòi trên 1 mm của pít tông *)
    fVoiCao     : LREAL;
    bBangSau    : BOOL;         (* băng đóng nắp không phải đứng chờ tay gạt *)
    bDu4, bTrong4 : BOOL;
    bBoMe       : BOOL;         (* mất chai khi vòi đang hạ *)

    nBom        : UINT;         (* bước của bơm *)
    fTgBom      : LREAL;

    nNap        : UINT;         (* bước của trạm đóng nắp *)
    fTgNap      : LREAL;
    fTgThay     : LREAL;        (* thấy chai dưới đầu siết được bao lâu *)
    fTgHetNap   : LREAL;
    fSietThap   : LREAL;
    bDuLuc      : BOOL;
    nLong       : UINT;         (* số chai liên tiếp không siết đủ lực *)

    nKiem       : UINT;         (* bước của trạm kiểm tra *)
    fTgKiem     : LREAL;
    bTrenDuong  : BOOL;         (* có chai giữa đầu siết và cuối trạm kiểm tra *)
    fTgDuong    : LREAL;
    bSaiCan, bSaiNap : BOOL;
    nSaiCan     : UINT;         (* số chai liên tiếp bị loại do cân *)

    nDaRot, nDaSiet, nDat, nLoaiCan, nLoaiNap : UINT;
END_VAR
VAR CONSTANT
    QUA_GIO     : LREAL := 10;      (* s *)
    SAI_SO      : LREAL := 0.5;     (* mm hoặc độ *)
    CHU_KY_YEN  : UINT := 3;
    TG_DUNG_BANG : LREAL := 0.35;   (* s, băng chắc chắn đã đứng, kẹp chắc chắn đã mở *)
    TG_SIET     : LREAL := 2;       (* s, siết lâu nhất *)
    TG_CAN      : LREAL := 0.4;     (* s, cân ổn định *)
    TG_XEP      : LREAL := 4;       (* s *)
    TG_HET_NAP  : LREAL := 5;       (* s *)
    ML_PIT_TONG : LREAL := 2.8274;  (* ml trên 1 mm pít tông *)
    ML_CHAI     : LREAL := 4.0715;  (* ml trên 1 mm mức nước trong thân chai *)
    CAO_VOI     : LREAL := 290;     (* mm, đầu vòi trên mặt băng khi trục ở 0 *)
    CAO_SIET    : LREAL := 330;     (* mm, đầu siết trên mặt băng khi trục ở 0 *)
    DAY_CHAI    : LREAL := 3;       (* mm *)
    CAO_NAP     : LREAL := 3;       (* mm, mặt nắp trên miệng chai *)
    HO_VOI      : LREAL := 30;      (* mm trên miệng chai khi chai chạy *)
    HO_SIET     : LREAL := 50;
    VAI_CHAI    : LREAL := 60;      (* mm, vai chai bắt đầu dưới miệng chai *)
    ML_VAI      : LREAL := 50;      (* ml, phần vai chai chứa thêm được *)
    DA_NANG     : LREAL := 25;      (* mm, đầu siết lên khỏi nắp thì được nhả kẹp *)
END_VAR
