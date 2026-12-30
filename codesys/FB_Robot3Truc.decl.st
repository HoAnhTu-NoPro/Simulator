(* Nội suy đường thẳng, cung tròn, vòng tròn trong không gian cho robot X-Y-Z.
   Cung và vòng tròn đi từ điểm đang đứng, qua điểm fVia, tới điểm fTarget.
   Gọi mỗi chu kỳ trong EtherCAT_Task, sau các khối FB_TrucTay. *)
FUNCTION_BLOCK FB_Robot3Truc
VAR_IN_OUT
    AxisX      : AXIS_REF_SM3;
    AxisY      : AXIS_REF_SM3;
    AxisZ      : AXIS_REF_SM3;
END_VAR
VAR_INPUT
    stLenh     : ST_LenhRobot;
    fMin       : ARRAY[1..3] OF LREAL;      (* hành trình cho phép của X, Y, Z, mm *)
    fMax       : ARRAY[1..3] OF LREAL;
END_VAR
VAR_OUTPUT
    stTrangThai : ST_TrangThaiRobot;
END_VAR
VAR
    nBuoc      : INT;           (* 0 chờ, 10 đang chạy, 20 kết thúc, 30 nghỉ giữa hai lần *)
    nLoi       : UINT;
    fChuKy     : LREAL;         (* s *)
    fTocDo     : LREAL;
    fGiaToc    : LREAL;
    fCong      : LREAL;         (* thay đổi tốc độ trong một chu kỳ *)
    fMuon      : LREAL;
    fS         : LREAL;         (* quãng đường đã chạy *)
    fV         : LREAL;         (* tốc độ trên đường chạy *)
    fDai       : LREAL;         (* chiều dài đường chạy *)
    fPhan      : LREAL;
    fChieu     : LREAL;
    bCung      : BOOL;          (* cung tròn hoặc vòng tròn *)
    bVong      : BOOL;          (* vòng tròn kín *)
    bNguoc     : BOOL;          (* đang chạy ngược về khi lặp *)
    bDung      : BOOL;
    bDenNoi    : BOOL;
    bHuy       : BOOL;
    bLenh      : BOOL;
    bDung3     : BOOL;          (* cả ba trục đứng yên *)
    bXong3     : BOOL;          (* cả ba trục đứng yên, mất nguồn hoặc báo lỗi *)
    fDau       : ARRAY[1..3] OF LREAL;      (* điểm đầu *)
    fQua       : ARRAY[1..3] OF LREAL;      (* điểm đi qua *)
    fCuoi      : ARRAY[1..3] OF LREAL;      (* điểm cuối *)
    fB         : ARRAY[1..3] OF LREAL;      (* điểm đầu tới điểm đi qua *)
    fC         : ARRAY[1..3] OF LREAL;      (* điểm đầu tới điểm cuối *)
    fN         : ARRAY[1..3] OF LREAL;      (* pháp tuyến mặt phẳng của cung *)
    fP         : ARRAY[1..3] OF LREAL;
    fQ         : ARRAY[1..3] OF LREAL;
    fTam       : ARRAY[1..3] OF LREAL;      (* tâm cung *)
    fU         : ARRAY[1..3] OF LREAL;      (* hướng từ tâm tới điểm đầu *)
    fW         : ARRAY[1..3] OF LREAL;      (* hướng chạy tại điểm đầu *)
    fBB, fCC, fNN, fBC : LREAL;
    fR         : LREAL;
    fQuet      : LREAL;         (* góc quét, luôn dương *)
    fGoc       : LREAL;
    fCos, fSin : LREAL;
    fVuon      : LREAL;         (* tầm vươn của một trục trên vòng tròn *)
    i          : INT;
    fDat       : ARRAY[1..3] OF LREAL;      (* vị trí đặt *)
    fVel       : ARRAY[1..3] OF LREAL;      (* tốc độ đặt *)
    fbTheo1, fbTheo2, fbTheo3 : SMC_FollowPositionVelocity;
    fbHalt1, fbHalt2, fbHalt3 : MC_Halt;
    tNghi      : TON;
    rLine, rArc, rCircle : R_TRIG;
END_VAR
VAR CONSTANT
    PI         : LREAL := 3.14159265358979;
END_VAR
