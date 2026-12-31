(* Chạy tay một trục SoftMotion theo lệnh từ cửa sổ AxisSim.
   Gọi mỗi chu kỳ trong EtherCAT_Task. Mỗi trục dùng một khối riêng. *)
FUNCTION_BLOCK FB_TrucTay
VAR_IN_OUT
    Axis       : AXIS_REF_SM3;
END_VAR
VAR_INPUT
    stLenh     : ST_LenhTay;
END_VAR
VAR_OUTPUT
    stTrangThai : ST_TrangThaiTay;
END_VAR
VAR
    nBuoc      : INT;           (* 0 chờ, 9-10 chạy tới, 19-50 chạy lặp, 60 về home *)
    fDich      : LREAL;
    fTocDo     : LREAL;
    fGiaToc    : LREAL;
    fDungXe    : LREAL;         (* quãng đường cần để dừng khi Jog *)
    bJogLui    : BOOL;
    bJogTien   : BOOL;
    bDich      : BOOL;          (* đích nằm trong hành trình *)

    fbPower    : MC_Power;
    fbReset    : MC_Reset;
    fbMoLai    : SMC3_ReinitDrive;
    bMoLai     : BOOL;          (* đang nối lại trục sau khi mất truyền thông *)
    bXoaLoi    : BOOL;          (* xóa lỗi drive sau khi nối lại *)
    fbStop     : MC_Stop;
    fbJog      : MC_Jog;
    fbMove     : MC_MoveAbsolute;
    fbHome     : MC_Home;
    tNghi      : TON;
    rMove, rShuttle, rHome : R_TRIG;
END_VAR
