(* Trạng thái gửi về cửa sổ AxisSim. Mỗi biến gán vào một kênh "PLC ..." của slave AXISSIM-WSR. *)
TYPE ST_TrangThaiSorter :
STRUCT
    nRunning    : UINT;  (* 1: đang chạy *)
    nErrorID    : UINT;  (* 1 dừng khẩn cấp, 2 va chạm, 3 trục servo, 4 module I/O, 10 khoảng cách kiện quá ngắn: bánh xe không kịp xoay giữa hai kiện. Tăng khoảng cách hoặc giảm tốc độ băng., 11 mất xung đo băng, không theo dõi được kiện, 12 quá nhiều kiện trên băng, 20 kiện không rời băng tách, 21 mắt thần băng tách báo sai: kiện đi qua mà không được thả, 22 kiện không tới mắt thần máy quét, 23 kẹt kiện ở mắt thần máy quét, 24 máy quét không trả lời ba kiện liên tiếp, 31 mắt thần trước trạm 1 hỏng: trạm sau thấy kiện mà nó không thấy, 32 mắt thần trước trạm 2 hỏng: trạm sau thấy kiện mà nó không thấy, 33 mắt thần trước trạm 3 hỏng: cuối băng thấy kiện mà nó không thấy, 34 mắt thần cuối băng không thấy ba kiện liên tiếp, 41 kẹt kiện ở mắt thần trước trạm 1, 42 kẹt kiện ở mắt thần trước trạm 2, 43 kẹt kiện ở mắt thần trước trạm 3, 44 kẹt kiện ở mắt thần cuối băng, 51 bánh xe trạm 1 không tới góc đặt, 52 bánh xe trạm 2 không tới góc đặt, 53 bánh xe trạm 3 không tới góc đặt, 61 kiện rẽ ở trạm 1 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng, 62 kiện rẽ ở trạm 2 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng, 63 kiện rẽ ở trạm 3 không tới máng: kẹt ở cửa máng, bị lấy đi, hoặc hỏng mắt thần máng, 64 cuối băng đầy, không ai lấy kiện, 71 mắt thần báo đầy của trạm 1 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che, 72 mắt thần báo đầy của trạm 2 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che, 73 mắt thần báo đầy của trạm 3 không thấy kiện đã vào máng, hoặc mắt thần cửa máng bị che, 74 mắt thần báo đầy ở cuối băng không thấy kiện đã đi qua *)
    nStepInfeed : UINT;  (* bước: cấp kiện *)
    nStepBed1   : UINT;  (* bước: trạm rẽ 1 *)
    nStepBed2   : UINT;  (* bước: trạm rẽ 2 *)
    nStepBed3   : UINT;  (* bước: trạm rẽ 3 *)
    nSorted     : UINT;  (* đúng máng *)
    nMissorted  : UINT;  (* sai máng *)
    nUnread     : UINT;  (* không đọc được *)
    nRefused    : UINT;  (* không rẽ được *)
    nLost       : UINT;  (* mất dấu *)
    nUnknown    : UINT;  (* kiện lạ *)
END_STRUCT
END_TYPE
