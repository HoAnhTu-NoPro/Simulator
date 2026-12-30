(* Tay máy 6 trục: chạy khớp, hoặc đưa đầu dụng cụ theo đường thẳng, cung tròn, vòng tròn.
   Đường thẳng và cung tròn xoay dụng cụ đều tới hướng A, B, C của đích; vòng tròn giữ nguyên hướng.
   Trước khi chạy, cả đường được kiểm tra tại 200 điểm và tốc độ được giảm nếu có khớp không theo kịp.
   Gọi mỗi chu kỳ trong EtherCAT_Task, sau các khối FB_TrucTay. *)
FUNCTION_BLOCK FB_TayMay6Truc
VAR_IN_OUT
    Axis1      : AXIS_REF_SM3;
    Axis2      : AXIS_REF_SM3;
    Axis3      : AXIS_REF_SM3;
    Axis4      : AXIS_REF_SM3;
    Axis5      : AXIS_REF_SM3;
    Axis6      : AXIS_REF_SM3;
END_VAR
VAR_INPUT
    stLenh     : ST_LenhTayMay;
    fMin       : ARRAY[1..6] OF LREAL;      (* giới hạn góc của từng khớp, độ *)
    fMax       : ARRAY[1..6] OF LREAL;
END_VAR
VAR_OUTPUT
    stTrangThai : ST_TrangThaiTayMay;
END_VAR
VAR
    pTruc      : ARRAY[1..6] OF POINTER TO AXIS_REF_SM3;
    nBuoc      : INT;           (* 0 chờ, 10 đang chạy, 20 kết thúc, 30 nghỉ giữa hai lần *)
    nLoi       : UINT;
    fbThuan    : FB_ThuanTayMay;            (* vị trí đặt hiện tại của đầu dụng cụ *)
    stDuong    : ST_DuongTayMay;
    fbDuong    : FB_DuongTayMay;
    fChuKy     : LREAL;         (* s *)
    fTocDo     : LREAL;         (* trên đường chạy *)
    fGiaToc    : LREAL;
    fTocDoKhop : LREAL;         (* độ/s *)
    fGiaTocKhop : LREAL;
    fCong      : LREAL;         (* thay đổi tốc độ trong một chu kỳ *)
    fMuon      : LREAL;
    fS         : LREAL;         (* quãng đường đã chạy *)
    fV         : LREAL;
    fDai       : LREAL;         (* chiều dài đường chạy: mm, hoặc độ khi chạy khớp *)
    fPhan      : LREAL;
    bVong      : BOOL;          (* vòng tròn kín *)
    bNguoc     : BOOL;          (* đang chạy ngược về khi lặp *)
    bDung      : BOOL;
    bDenNoi    : BOOL;
    bHuy       : BOOL;
    bLenh      : BOOL;
    bDung6     : BOOL;          (* cả 6 khớp đứng yên *)
    bXong6     : BOOL;          (* cả 6 khớp đứng yên, mất nguồn hoặc báo lỗi *)
    fQua       : ARRAY[1..3] OF LREAL;      (* điểm mà cung đi qua *)
    fB         : ARRAY[1..3] OF LREAL;      (* điểm đầu tới điểm đi qua *)
    fC         : ARRAY[1..3] OF LREAL;      (* điểm đầu tới điểm cuối *)
    fN         : ARRAY[1..3] OF LREAL;      (* pháp tuyến mặt phẳng của cung *)
    fP         : ARRAY[1..3] OF LREAL;
    fQ         : ARRAY[1..3] OF LREAL;
    fBB, fCC, fNN, fBC : LREAL;
    fCos, fSin : LREAL;
    fSA, fCA, fSB, fCB, fSC, fCC2 : LREAL;  (* sin và cos của hướng đích *)
    fDich      : ARRAY[1..3, 1..3] OF LREAL;        (* hướng dụng cụ ở đích *)
    fM         : ARRAY[1..3, 1..3] OF LREAL;        (* phép xoay từ hướng đầu tới hướng đích *)
    fLech      : ARRAY[1..3] OF LREAL;
    fKiem      : ARRAY[1..6] OF LREAL;      (* góc khớp khi kiểm tra đường *)
    fTruoc     : ARRAY[1..6] OF LREAL;
    fDoi       : ARRAY[1..6] OF LREAL;
    fDoan      : LREAL;                     (* khoảng cách hai điểm kiểm tra *)
    fDoiMoi    : LREAL;
    fDoc       : LREAL;
    i, j, k    : INT;
    fDat       : ARRAY[1..6] OF LREAL;      (* góc đặt *)
    fCu        : ARRAY[1..6] OF LREAL;
    fVel       : ARRAY[1..6] OF LREAL;      (* tốc độ đặt *)
    fbTheo     : ARRAY[1..6] OF SMC_FollowPositionVelocity;
    fbHalt     : ARRAY[1..6] OF MC_Halt;
    tNghi      : TON;
    rJoint, rLine, rArc, rCircle : R_TRIG;
END_VAR
VAR CONSTANT
    PI         : LREAL := 3.14159265358979;
    RAD        : LREAL := 0.0174532925199433;
    DIEM       : INT := 200;    (* số đoạn khi kiểm tra đường *)
END_VAR
