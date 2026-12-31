(* Chương trình tự động của máy wheel sorter phân loại.
   Trục 1, 2, 3: góc của bánh xe ở trạm rẽ 1, 2, 3 (độ), 0 là đi thẳng, dương là rẽ trái.
   Khối giữ danh sách các kiện trên băng chính, dời chúng theo xung đo băng và đối chiếu
   với từng mắt thần. Việc theo dõi vẫn chạy khi máy dừng, vì băng còn trôi thêm một đoạn.
   Máng số 1 đến 6: trái 1, phải 1, trái 2, phải 2, trái 3, phải 3. Máng 7 ở cuối băng.
   Khối này chỉ đọc cảm biến và ra lệnh vị trí, phần chạy trục nằm trong PLC_SORTER. *)
FUNCTION_BLOCK FB_Sorter
VAR_INPUT
    stVao       : ST_VaoSorter;
    stCongThuc  : ST_CongThucSorter;
    fDt         : LREAL;                    (* s, thời gian từ lần gọi trước *)
    fViTri      : ARRAY[1..3] OF LREAL;     (* góc thực tế của bánh xe *)
    bSanSang    : ARRAY[1..3] OF BOOL;      (* có nguồn, không lỗi *)
    bDangChay   : ARRAY[1..3] OF BOOL;      (* trục đang chuyển động *)
    bIoOk       : BOOL := TRUE;             (* đủ các module I/O ở OP *)
END_VAR
VAR_OUTPUT
    stRa        : ST_RaSorter;
    stTrangThai : ST_TrangThaiSorter;
    bChay       : BOOL;                     (* máy đang chạy; FALSE thì các trục phải dừng *)
    fDich       : ARRAY[1..3] OF LREAL;     (* góc mà trục phải tới khi bChay *)
    fTocDo      : ARRAY[1..3] OF LREAL;
    fGiaToc     : ARRAY[1..3] OF LREAL;
END_VAR
VAR
    nLoi        : UINT;
    nLoiMoi     : UINT;         (* lỗi đầu tiên của chu kỳ này *)
    bDaBatDau   : BOOL;         (* đã Start từ lần làm mới gần nhất *)
    bLamMoi     : BOOL;         (* máy đã được dọn, Reset phải làm lại từ đầu *)
    bSanCo      : BOOL;         (* bánh xe đã về đúng góc sau khi Start *)
    bBangChinh  : BOOL;         (* băng chính đang được lệnh chạy *)
    bCho        : BOOL;         (* băng chính phải tạm dừng *)
    i, j, k, c  : INT;

    (* Kiện trên băng chính, kiện đi trước đứng đầu danh sách *)
    n           : INT;
    fO          : ARRAY[1..24] OF LREAL;    (* mép trước đã đi được bao xa từ mắt thần máy quét *)
    fDai        : ARRAY[1..24] OF LREAL;
    nDia        : ARRAY[1..24] OF INT;      (* máng 1 đến 6, 0 là cuối băng *)
    nMat        : ARRAY[1..24] OF INT;      (* mắt thần kế tiếp, 5 là hết *)
    nBan        : ARRAY[1..24] OF INT;      (* bàn bánh xe kế tiếp, 4 là hết *)
    nHut        : ARRAY[1..24] OF INT;      (* số của mắt thần không thấy kiện này, 0 là không có *)
    bDoc        : ARRAY[1..24] OF BOOL;     (* máy quét đã trả lời *)
    bLoai       : ARRAY[1..24] OF BOOL;     (* phải đi tới cuối băng *)
    bChot       : ARRAY[1..24] OF BOOL;     (* đã giữ chỗ trong máng *)
    bHo         : ARRAY[1..24] OF BOOL;     (* đang dưới mắt thần, đang đo lại chiều dài *)
    bBo         : ARRAY[1..24] OF BOOL;     (* đã ra khỏi danh sách *)

    (* Kiện đã rẽ, đang trên đường xuống phần dưới của máng *)
    nR          : INT;
    nRMang      : ARRAY[1..24] OF INT;
    fRDai       : ARRAY[1..24] OF LREAL;
    nRBuoc      : ARRAY[1..24] OF INT;      (* 0: đang tới, 1: ở mắt thần cửa máng, 2: đã qua *)
    fRTg        : ARRAY[1..24] OF LREAL;    (* bước 0: mm băng đã chạy, bước 2: s *)
    bRSai       : ARRAY[1..24] OF BOOL;
    bRBo        : ARRAY[1..24] OF BOOL;

    (* Cảm biến của chu kỳ trước và sườn của chúng *)
    bXungCu, bDocCu, bKhongDocCu, bQuet : BOOL;
    bMat        : ARRAY[1..4] OF BOOL;
    bMatCu      : ARRAY[1..4] OF BOOL;
    bVao        : ARRAY[1..7] OF BOOL;      (* mắt thần cửa máng, 7 là cuối băng *)
    bVaoCu      : ARRAY[1..7] OF BOOL;
    bThap       : ARRAY[1..7] OF BOOL;
    bThapCu     : ARRAY[1..7] OF BOOL;
    bToi, bQua, bDuoi, bTot, bXau, bThay, bDau, bGan : BOOL;

    (* Ba bàn bánh xe *)
    nHuong      : ARRAY[1..3] OF INT;       (* 1 trái, -1 phải, 0 thẳng *)
    fRoi        : ARRAY[1..3] OF LREAL;     (* mm băng còn phải chạy tới khi kiện rẽ rời bàn *)
    bTuQuay     : ARRAY[1..3] OF BOOL;      (* bàn tự quay để đẩy kiện của nó ra khi băng chờ *)
    nBuocBan    : ARRAY[1..3] OF UINT;
    bBan        : BOOL;
    nKe, nMuon, nMa : INT;
    fDung, fLech, fCan : LREAL;

    (* Mắt thần đang bị che: mm băng đã chạy từ lúc đó *)
    fChe        : ARRAY[1..4] OF LREAL;
    fCheQuet    : LREAL;
    fKet        : ARRAY[1..4] OF LREAL;     (* như trên, tính lại từ mỗi lần Start *)
    fKetMax     : ARRAY[1..4] OF LREAL;
    fKetQuet    : LREAL;

    (* Cấp kiện và băng chính *)
    nBuoc       : UINT;
    nTha        : INT;          (* kiện đã thả mà máy quét chưa thấy *)
    fTha        : LREAL;
    fCachQuet, fCachTach : LREAL;           (* mm từ khi kiện trước rời máy quét, rời băng tách *)
    nCam, nHutCuoi : INT;
    fDi, fRoiThem, fKhoang : LREAL;
    fVBang      : LREAL;        (* tốc độ mà băng chính phải đang có *)
    fTuXung     : LREAL;        (* mm băng chạy theo tốc độ đó từ xung cuối *)
    fDaTinh     : LREAL;        (* phần đã cộng vào vị trí kiện *)
    fTgXung, fTgCho, fTgCuoi : LREAL;
    bDay        : ARRAY[1..7] OF BOOL;      (* máng đầy *)
    fTgDay      : ARRAY[1..7] OF LREAL;
    fTgTrong    : ARRAY[1..7] OF LREAL;
    nMu         : ARRAY[1..7] OF INT;       (* số kiện đã tới mà mắt thần báo đầy chưa thấy *)
    fTgDung     : ARRAY[1..6] OF LREAL;     (* kiện đã ở mắt thần cửa máng bao lâu *)

    nDungMang, nSaiMang, nKhongDoc, nTuChoi, nMatDau, nLa : UINT;
END_VAR
VAR CONSTANT
    TOI_DA      : INT := 24;
    (* Chiều dài dọc băng, mm từ mắt thần máy quét *)
    MAT_1       : LREAL := 1950;    (* mắt thần trước trạm 1 *)
    BAN_1       : LREAL := 2300;    (* đầu bàn bánh xe 1 *)
    BUOC_TRAM   : LREAL := 1400;    (* từ trạm này tới trạm sau *)
    MAT_CUOI    : LREAL := 6250;
    DAI_BAN     : LREAL := 650;
    XUNG        : LREAL := 50;      (* mm mỗi cạnh xung *)
    GIA_TOC     : LREAL := 6000;    (* gia tốc và gia tốc hãm của băng, mm/s2 *)
    CUA_SO      : LREAL := 120;     (* kiện được lệch chừng này so với tính toán *)
    KIEN_DAI    : LREAL := 600;     (* kiện dài nhất *)
    DOC_TRUOC   : LREAL := 800;     (* máy quét phải trả lời trước điểm này *)
    TOI_QUET    : LREAL := 1800;    (* kiện được thả phải tới máy quét trong đoạn này *)
    TOI_MANG    : LREAL := 1800;    (* kiện rẽ phải tới mắt thần máng trong đoạn này *)
    KHOI_DONG   : LREAL := 120;     (* băng chính chạy chừng này thì kiện đang chờ mới đi *)
    KHAC        : LREAL := 75;      (* chiều dài lệch hơn chừng này là kiện khác *)
    CHO_MANG    : LREAL := 1000;    (* chỗ trong máng phía trên mắt thần báo đầy *)
    TG_DAY      : LREAL := 0.8;     (* s *)
    TG_TRONG    : LREAL := 0.5;
    TG_DUNG     : LREAL := 1.5;     (* lâu hơn thì kiện đang đứng ở cửa máng *)
    TG_YEN      : LREAL := 3;
    TG_PHAN_UNG : LREAL := 0.1;     (* từ lúc ra lệnh tới lúc bánh xe xoay, có dự phòng *)
    QUA_GIO_XOAY : LREAL := 5;
    QUA_GIO_CUOI : LREAL := 30;
    SAI_GOC     : LREAL := 1.5;     (* độ *)
END_VAR
