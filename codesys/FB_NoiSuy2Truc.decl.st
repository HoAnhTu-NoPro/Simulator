(* Nội suy đường thẳng, cung tròn, vòng tròn cho 2 trục SoftMotion.
   Gọi mỗi chu kỳ trong EtherCAT_Task, sau các khối FB_TrucTay.
   Chỉ đổi Axis1, Axis2 khi stTrangThai.bBusy = FALSE. *)
FUNCTION_BLOCK FB_NoiSuy2Truc
VAR_IN_OUT
    Axis1      : AXIS_REF_SM3;
    Axis2      : AXIS_REF_SM3;
END_VAR
VAR_INPUT
    stLenh     : ST_LenhNoiSuy;
    fMin1      : LREAL;         (* hành trình cho phép, mm *)
    fMax1      : LREAL;
    fMin2      : LREAL;
    fMax2      : LREAL;
END_VAR
VAR_OUTPUT
    stTrangThai : ST_TrangThaiNoiSuy;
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
    bNguoc     : BOOL;          (* đang chạy ngược về khi lặp *)
    bDung      : BOOL;
    bDenNoi    : BOOL;
    bHuy       : BOOL;
    bLenh      : BOOL;
    fDau1, fDau2   : LREAL;     (* điểm đầu *)
    fCuoi1, fCuoi2 : LREAL;     (* điểm cuối *)
    fTam1, fTam2   : LREAL;     (* tâm cung *)
    fR         : LREAL;
    fGocDau    : LREAL;
    fQuet      : LREAL;         (* góc quét, dương là ngược chiều kim đồng hồ *)
    fGoc       : LREAL;
    fDayCung   : LREAL;
    fCao       : LREAL;
    fLan       : LREAL;
    i          : INT;
    fDat1, fDat2   : LREAL;     (* vị trí đặt *)
    fVel1, fVel2   : LREAL;     (* tốc độ đặt *)
    fbTheo1, fbTheo2 : SMC_FollowPositionVelocity;
    fbHalt1, fbHalt2 : MC_Halt;
    tNghi      : TON;
    rLine, rArc, rCircle : R_TRIG;
END_VAR
VAR CONSTANT
    PI         : LREAL := 3.14159265358979;
END_VAR
