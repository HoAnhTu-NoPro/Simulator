# AxisSim (bản Rust)

AxisSim mô phỏng các trục tuyến tính dùng servo EtherCAT CiA 402. Mỗi trục chạy riêng lẻ. Bạn thêm, sửa hoặc xóa từng trục ngay trong cửa sổ, tối đa 16 trục.

Mỗi trục có hai cách điều khiển:

- **PLC:** CODESYS điều khiển trục qua EtherCAT, như với servo thật.
- **Chạy tay:** Jog, chạy tới vị trí, chạy lặp giữa hai điểm và về home ngay trong AxisSim, không cần CODESYS.

Khi PLC đưa drive lên OP, trục tự chuyển về điều khiển bởi PLC.

![Palletizer đang chạy](docs/palletizer.png)

## Cài đặt

1. Tải [`AxisSim-Setup-0.11.0.exe`](https://github.com/HoAnhTu-NoPro/Simulator/raw/main/bo-cai/AxisSim-Setup-0.11.0.exe) (thư mục `bo-cai` của kho này) rồi mở lên. Bộ cài không cần quyền admin, chép vào `%LOCALAPPDATA%\Programs\AxisSim`.
2. Cập nhật: đóng AxisSim rồi chạy bộ cài bản mới. File cài đặt `axissim.json` được giữ nguyên.
3. Muốn nối với CODESYS thì cần thêm [Npcap](https://npcap.com). Bộ cài sẽ nhắc nếu máy chưa có.

Bộ cài chưa có chữ ký số, nên Windows SmartScreen có thể cảnh báo ở lần mở đầu tiên.

## Chạy

1. Mở `axissim.exe`. Lần đầu có sẵn một trục X.
2. Chọn chức năng, rồi bấm **Thêm trục** nếu cần. Cài đặt được lưu vào `axissim.json` cạnh chương trình.
3. Muốn chạy tay: chọn trục, bấm **Chạy tay**, rồi **Cấp nguồn**.

## Gán biến PLC cho các nút

Khi PLC điều khiển trục, các nút trong cửa sổ không tự kéo trục mà gửi lệnh xuống PLC qua EtherCAT. Chương trình PLC đọc các biến đó và chạy trục bằng MC_Power, MC_Jog, MC_MoveAbsolute, MC_Home.

1. Cài `AxisSim.xml` mới (revision 2) vào Device Repository. Trong project, chuột phải từng slave, chọn **Update Device** và chọn revision mới.
2. Mở slave của trục, vào **EtherCAT I/O Mapping**. Các kênh `Panel ...` là lệnh từ cửa sổ, các kênh `PLC ...` là trạng thái gửi về. Gán mỗi kênh vào một biến.
3. Nút **Bảng gán biến PLC** trong AxisSim liệt kê từng nút, kênh, kiểu, biến mẫu và giá trị đang gửi.

Thư mục `codesys` có chương trình mẫu: `ST_LenhTay`, `ST_TrangThaiTay`, `GVL_AxisSim`, khối `FB_TrucTay` (mỗi trục một khối), khối `FB_NoiSuy2Truc` và `PLC_TAY`. Gọi `PLC_TAY` trong EtherCAT_Task thay cho `PLC_PRG`, vì hai chương trình không được cùng điều khiển một trục. Project cần có thư viện `Standard` (chứa `TON` và `R_TRIG`).

Các nút bấm một lần gửi xung 0,2 giây. Nút Jog giữ TRUE khi đang nhấn. Phương pháp home là tham số của drive (0x6098), không phải biến PLC. Các nút giả lập sự cố cũng không gửi xuống PLC.

Project cũ dùng ESI revision 1 vẫn chạy được, nhưng các nút sẽ bị khóa khi PLC điều khiển.

## Chọn chức năng và lưu cấu hình

Khi mở, AxisSim hỏi chạy chức năng nào: **Trục riêng lẻ**, **Nội suy 2 trục**, **Robot 3 trục X-Y-Z**, **Tay máy 6 trục**, **Palletizer xếp bao**, **Pick and place xếp khay**, **Wheel sorter phân loại kiện**, **Kho tự động AS/RS**, **Chiết rót đóng nắp**, **Cưa bay cắt ống** hoặc **Quấn màng pallet**. Mỗi lần chỉ một chức năng chạy và chỉ các slave của nó trả lời PLC. Bấm **Đổi chức năng** để quay lại (cần dừng PLC trước).

- Mỗi chức năng giữ riêng danh sách trục và các ô nhập. Card mạng, nền sáng/tối và cỡ cửa sổ dùng chung.
- Mọi thay đổi được tự lưu sau khoảng 1 giây vào `axissim.json` cạnh file exe. Vị trí trục, trạng thái nguồn và chế độ chạy tay không được lưu.
- `axissim.json` của bản cũ được chuyển sang tự động. File hỏng được giữ lại ở `axissim.json.bak`.
- Muốn mở thẳng một chức năng, tạo shortcut với `axissim.exe --function single`, `--function pair`, `--function robot`, `--function arm`, `--function pallet`, `--function pick`, `--function sorter`, `--function storage`, `--function filler`, `--function saw` hoặc `--function wrapper`.
- Không mở được hai cửa sổ cùng lúc từ một thư mục, vì cả hai sẽ cùng trả lời một PLC.

## Nội suy 2 trục

Chức năng **Nội suy 2 trục** cho hai trục chạy cùng nhau theo đường thẳng, cung tròn (đích và bán kính) hoặc vòng tròn (tâm). Màn hình vẽ hai trục như máy thật nhìn từ trên xuống: ray trục ngang cố định, bàn trượt của nó mang theo ray trục đứng. Hai trục chạy theo vị trí thực tế, chấm tròn trên ray là công tắc hành trình và cảm biến home (đổi màu cam khi tác động). Đường sẽ chạy và vết chạy thật vẽ chồng lên đó, bên dưới là vị trí, tốc độ, sai lệch và lực của từng trục. Có thể chạy tay không cần PLC, hoặc để PLC điều khiển.

- Mở **Cài đặt trục và biến PLC** để chọn trục ngang và trục đứng, sửa trục hoặc xem bảng gán biến. Các lệnh nội suy đi qua một slave riêng, `AXISSIM-2D`, luôn nằm sau trục cuối cùng. Project CODESYS phải có slave đó ở đúng vị trí này.
- `AxisSim.xml` mới có thêm mô tả của slave `AXISSIM-2D`. Mô tả của trục không đổi.
- Các kênh `Path ...` là lệnh từ cửa sổ, các kênh `PLC path ...` là trạng thái gửi về.
- Khối `FB_NoiSuy2Truc` tự tính đường chạy và ghi vị trí cho hai trục bằng `SMC_FollowPositionVelocity`, nên không cần thư viện CNC hay Robotics.
- Trên cung tròn, tốc độ tự giảm để gia tốc hướng tâm không vượt gia tốc đã đặt.
- Mã lỗi: 65001 đích trùng điểm đầu, 65002 bán kính quá nhỏ, 65003 ra ngoài hành trình, 65004 trục chưa có nguồn hoặc đang chạy, 65005 chọn trục sai, 65006 một trục bị dừng hoặc báo lỗi giữa chừng.

## Robot 3 trục X-Y-Z

Trục X mang trục Y, trục Y mang trục Z, đầu công tác hướng xuống. Hình 3D chạy theo vị trí thực tế của ba trục. Kéo chuột để xoay, lăn chuột để phóng to, hoặc bấm **3D**, **Trên**, **Trước**, **Cạnh**.

- **Thẳng:** từ điểm đang đứng tới đích X, Y, Z.
- **Cung tròn:** từ điểm đang đứng, qua điểm **Đi qua**, tới đích.
- **Vòng tròn:** vòng kín qua điểm đang đứng, điểm 2 và điểm 3.
- Mặc định Z = 0 ở trên cùng và chiều dương hướng xuống. Đổi chiều trong **Cài đặt trục và biến PLC**; việc này chỉ đổi hình vẽ.
- Thứ tự slave: X, Y, Z, `AXISSIM-3D`. Cài lại `AxisSim.xml` để CODESYS có slave này.
- Chương trình mẫu: `ST_LenhRobot`, `ST_TrangThaiRobot`, `GVL_Robot`, khối `FB_Robot3Truc` và `PLC_ROBOT`, cùng khối `FB_TrucTay` và hai kiểu dữ liệu của nó. Gọi `PLC_ROBOT` trong EtherCAT_Task.
- **Về home** cho cả ba trục chạy cùng lúc.
- Mã lỗi giống nội suy 2 trục, thêm 65007: ba điểm thẳng hàng hoặc trùng nhau.

## Tay máy 6 trục

Sáu khớp xoay J1 đến J6, cổ tay cầu. Khi mọi khớp ở 0 độ, tay trên thẳng đứng, cẳng tay và dụng cụ chỉ ra trước theo X. J2, J3, J5 dương là ngả về trước và cúi xuống. Encoder coi như tuyệt đối nên không cần về home.

- **Khớp:** sáu khớp cùng xuất phát và cùng tới góc đặt. **Thẳng**, **Cung**, **Vòng:** đầu dụng cụ chạy trong không gian; đường thẳng và cung xoay dụng cụ đều tới hướng A, B, C của đích, vòng tròn giữ nguyên hướng.
- A, B, C là góc xoay quanh Z, rồi Y, rồi X. Dụng cụ chỉ theo trục Z của nó (màu xanh dương trên hình). Hướng thẳng xuống là A tùy ý, B = 0, C = 180.
- **Chạy từng khớp:** giữ nút − hoặc + của khớp. **Lấy vị trí đang đứng** ghi vị trí hiện tại vào ô đích.
- Cả đường được kiểm tra trước khi chạy. Nếu có khớp không theo kịp, tốc độ của cả đường tự giảm. Tay máy giữ nguyên tư thế (vai, khuỷu, cổ tay) khi chạy thẳng, cung, vòng; muốn đổi tư thế thì chạy khớp.
- Chiều dài các khâu, giới hạn góc và tốc độ khớp sửa trong **Kích thước tay máy, khớp và biến PLC**. Chiều dài được gửi xuống PLC, nên không phải sửa chương trình PLC.
- Thứ tự slave: J1 đến J6, `AXISSIM-6R`. Cài lại `AxisSim.xml` để CODESYS có slave này. Mỗi trục SoftMotion tính bằng độ, 10000 xung là 1 độ.
- Chương trình mẫu: `ST_LenhTayMay`, `ST_TrangThaiTayMay`, `ST_DuongTayMay`, `GVL_TayMay`, `F_GocDo`, `FB_ThuanTayMay`, `FB_DuongTayMay`, `FB_TayMay6Truc` và `PLC_TAYMAY`, cùng khối `FB_TrucTay` và hai kiểu dữ liệu của nó. Gọi `PLC_TAYMAY` trong EtherCAT_Task.
- Mã lỗi: 65001 đích trùng điểm đầu, 65003 khớp vượt giới hạn góc, 65004 khớp chưa có nguồn hoặc đang chạy, 65006 một khớp bị dừng hoặc báo lỗi, 65007 ba điểm thẳng hàng, 65008 ngoài tầm với, 65009 đường chạy qua điểm kỳ dị (cổ tay duỗi thẳng, hoặc cổ tay nằm trên trục J1).
- Không kiểm tra va chạm giữa các khâu hoặc với sàn.

## Palletizer xếp bao

Dây chuyền xếp bao lên pallet: máy đóng bao, băng tải nghiêng, con lăn ép bao, kẹp xoay, băng xếp hàng, tấm đẩy, cửa lớp, bàn nâng, kho pallet rỗng và băng ra. Mỗi lớp có 5 bao (một hàng 2 bao dọc, một hàng 3 bao xoay 90 độ), các lớp đảo thứ tự hàng để gối lên nhau.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Công thức:** số lớp (1 đến 10), chiều cao bao, nhịp cấp bao, tốc độ băng và ba trục servo. Với công thức mặc định, mỗi pallet 6 lớp mất khoảng 2 phút.
- **Giả lập sự cố:** hết bao, kẹt bao, mất khí nén, hỏng mắt thần, lỗi drive, đứt cáp trước từng trục hoặc từng module I/O.
- **Va chạm:** nếu chương trình ra lệnh sai (mở cửa lớp khi chưa có pallet, nâng chồng bao vào cửa lớp, hạ tấm đẩy lên bao...) máy dừng và báo lý do. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại.
- **Dọn máy:** nút này cũng hiện khi máy báo lỗi mà chưa va chạm. Dùng khi đã xóa lỗi mà máy vẫn báo lỗi lại, ví dụ mắt thần hỏng làm lọt một bao.
- Kéo chuột trái để xoay hình, chuột phải để dời, lăn chuột để phóng to.

### Mạng EtherCAT

Mỗi trạm ở xa có một module I/O 16 vào, 16 ra riêng. Thứ tự slave:

| Slave | Thiết bị | Việc |
|---|---|---|
| 1 đến 3 | `AXISSIM-L1` | Trục xoay (độ), đẩy (mm), nâng (mm) |
| 4 | `AXISSIM-PAL` | Tủ điều khiển: nút bấm, đèn, công thức, trạng thái |
| 5 | `AXISSIM-IO16` | `IO_CapBao`: băng tải, ép bao, kẹp xoay |
| 6 | `AXISSIM-IO16` | `IO_XepLop`: băng xếp hàng, tấm đẩy, ép vuông, tấm nén, cửa lớp |
| 7 | `AXISSIM-IO16` | `IO_Pallet`: kho pallet, băng cấp, bàn nâng, băng ra |

Nút **Bảng gán biến PLC** liệt kê từng kênh DI, DO với biến mẫu. Cả ba trục dùng 10000 xung cho 1 mm hoặc 1 độ, encoder tuyệt đối nên không cần về home.

### Chương trình CODESYS

- `ST_VaoPallet`, `ST_RaPallet`, `ST_CongThucPallet`, `ST_TrangThaiPallet`, `GVL_Pallet`, `FB_Palletizer` (chu trình), `PLC_PALLET` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_PALLET` trong EtherCAT_Task. Tên ba trục SoftMotion: `Truc_Xoay`, `Truc_Day`, `Truc_Nang`.
- `codesys/tao-project/` có script tạo sẵn project: chạy trong CODESYS bằng **Tools > Scripting > Execute Script File**, `01_cai_esi.py` trước rồi `02_tao_palletizer.py`.
- Khi máy dừng, các nút chạy tay trong cửa sổ điều khiển từng trục qua PLC.
- Mã lỗi: 1 dừng khẩn cấp, 2 va chạm, 3 trục servo chưa sẵn sàng, 4 mất kết nối với một module I/O, 10 / 20 / 30 / 40 quá thời gian ở trạm xoay / xếp hàng / thả lớp / pallet.
- Khi một module I/O mất kết nối, máy dừng với lỗi 4 (lỗi 3 nếu PLC thấy mất trục trước). Nối lại cáp thì master tự đưa slave về OP, nhưng máy vẫn đứng yên tới khi bấm **Xóa lỗi** rồi **Chạy**. Nếu máy vẫn báo lỗi thì bấm **Dọn máy** trước. `PLC_PALLET` cần master tên `EtherCAT_Master_SoftMotion` và các slave có tên như script tạo ra.

`FB_Palletizer` đã được so từng chu kỳ với chu trình trong AxisSim bằng một bộ dịch ST riêng, và project tạo bằng script build được 0 lỗi trên CODESYS 3.5 SP19 Patch 5. Trên CODESYS Control Win, máy đã xếp xong 3 pallet liên tiếp không có mã lỗi: pallet đầu 147 giây, các pallet sau khoảng 121 giây. Đứt cáp trước từng module I/O thì máy dừng sau khoảng 40 đến 56 ms và chạy tiếp được sau khi nối lại.

## Pick and place xếp khay

![Máy pick and place đang xếp khay](docs/pick-and-place.png)

Cụm gantry ba trục servo X-Y-Z với một giác hút chân không: gắp phôi 80 x 80 x 50 mm ở cuối băng cấp phôi, đặt vào khay 4 x 3 ô trên băng khay. Phôi lỗi được cảm biến màu nhận ra và thả vào thùng. Khay được chặn lại, kẹp giữ khi xếp, đầy thì đi ra và khay rỗng kế tiếp vào.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. Với cài đặt mặc định, mỗi khay 12 phôi mất khoảng 55 giây. **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Dạy điểm:** chọn **Tay**, chạy đầu hút tới chỗ cần, rồi bấm **Lấy vị trí hiện tại** ở điểm gắp, ô khay đầu tiên hoặc thùng phôi lỗi. Cũng có thể gõ thẳng số. Các ô còn lại được tính từ số cột, số hàng và bước ô.
- **Tốc độ và nhịp:** tốc độ, gia tốc của X-Y và của Z, thời gian hút, nhịp cấp phôi, tốc độ băng cấp phôi, tỉ lệ phôi lỗi.
- **Giả lập sự cố:** hết phôi, hết khay, mất khí nén, hở chân không, hỏng mắt thần, lỗi drive, đứt cáp trước từng trục hoặc từng module I/O.
- **Va chạm:** đầu hút hoặc phôi đâm vào vật bên dưới, phôi rơi, phôi đặt lệch ô thì máy dừng và báo lý do. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại.

### Mạng EtherCAT của máy pick and place

| Slave | Thiết bị | Việc |
|---|---|---|
| 1 đến 3 | `AXISSIM-L1` | Trục X (600 mm), Y (1000 mm), Z (350 mm, dương là đi xuống) |
| 4 | `AXISSIM-PNP` | Tủ điều khiển: nút bấm, đèn, công thức, trạng thái |
| 5 | `AXISSIM-IO16` | `IO_Gap`: băng cấp phôi, cảm biến phôi, chân không |
| 6 | `AXISSIM-IO16` | `IO_Khay`: băng khay, chặn khay, kẹp khay |

Cả ba trục dùng 10000 xung cho 1 mm, encoder tuyệt đối nên không cần về home. Cài lại `AxisSim.xml` để CODESYS có slave `AXISSIM-PNP`.

### Chương trình CODESYS của máy pick and place

- `ST_VaoPick`, `ST_RaPick`, `ST_CongThucPick`, `ST_TrangThaiPick`, `GVL_Pick`, `FB_PickPlace` (chu trình), `PLC_PICK` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_PICK` trong EtherCAT_Task. Tên ba trục SoftMotion: `Truc_X`, `Truc_Y`, `Truc_Z`.
- Script tạo sẵn project: chạy `01_cai_esi.py` rồi `03_tao_pick_place.py` trong `codesys/tao-project/`.
- Mã lỗi: 1 dừng khẩn cấp, 2 va chạm, 3 trục servo chưa sẵn sàng, 4 mất kết nối với một module I/O, 10 không hút được phôi, 20 / 30 quá thời gian ở đầu gắp / trạm khay.
- Khi mất module I/O, máy dừng và chạy lại theo cùng cách với palletizer.

`FB_PickPlace` đã được so từng chu kỳ với chu trình trong AxisSim bằng một bộ dịch ST riêng (khoảng 550.000 chu kỳ, đủ mọi bước, có dừng giữa chừng và sự cố). Chương trình này và script tạo project **chưa chạy trên CODESYS thật**.

## Năm máy tự động khác

Năm máy này có cùng cách dùng với palletizer và pick and place: bấm **Chạy** là máy tự chạy không cần PLC, chọn **Tay** để thử từng tín hiệu và từng trục, có giả lập sự cố và có chương trình CODESYS mẫu. Mỗi máy có ba trục servo, một tủ điều khiển và từ ba đến bốn module I/O. Trang riêng của từng máy ghi hành trình trục, tín hiệu, công thức, sự cố và mã lỗi.

| Máy | Việc | Năng suất mặc định | Script tạo project |
|---|---|---|---|
| [Wheel sorter](docs/sorter.md) | Phân loại kiện theo mã vạch vào sáu máng bằng ba bàn bánh xe xoay | Khoảng 3000 kiện mỗi giờ | `04_tao_sorter.py` |
| [Kho tự động AS/RS](docs/storage.md) | Cẩu cất và lấy thùng ở 76 ô kệ, nhập trước xuất trước | Khoảng 14 giây một thùng vào và một thùng ra | `05_tao_storage.py` |
| [Chiết rót đóng nắp](docs/filler.md) | Rót bốn chai một lần, đóng nắp, cân và loại chai lỗi | Khoảng 31 chai mỗi phút | `06_tao_filler.py` |
| [Cưa bay cắt ống](docs/saw.md) | Bàn cưa chạy theo ống và cắt khi ống không dừng | 15 ống mỗi phút, dài 1000 mm | `07_tao_saw.py` |
| [Quấn màng pallet](docs/wrapper.md) | Bàn xoay quấn màng theo chiều cao tải, cắt màng, kiểm tra lớp màng | Khoảng 92 giây mỗi pallet | `08_tao_wrapper.py` |

![Wheel sorter đang phân loại kiện](docs/sorter.png)

Muốn chạy với CODESYS thì cài lại `AxisSim.xml` bằng `01_cai_esi.py`, sau đó chạy script của máy cần dùng. Các khối `FB_...` của năm máy đã được so từng chu kỳ với chương trình trong AxisSim bằng một bộ dịch ST riêng, kể cả khi lệnh tới trễ 24 ms như PLC thật. Năm chương trình này và script của chúng **chưa chạy trên CODESYS thật**.

`FB_TrucTay` của bản 0.11.0 sửa một lỗi: khi trục đang chạy mà nhận đích mới, khối cũ bỏ qua đích đó. Project đã tạo từ bản cũ vẫn dùng khối cũ cho tới khi bạn thay khối này. Bản sửa cũng chưa chạy trên CODESYS thật.

## Nối với CODESYS

1. Bấm **Kết nối**, chọn **Microsoft KM-TEST Loopback Adapter** (cùng một máy) hoặc card nối cáp sang máy chạy PLC. Cần có Npcap.
2. Mỗi trục là một slave EtherCAT. Số trục, thứ tự và số xung/mm phải giống trong project CODESYS.
3. Nếu CODESYS chưa có file ESI, bấm **Lưu file ESI cho CODESYS** rồi cài qua Device Repository.
4. Mở AxisSim **trước** khi chạy PLC. Nếu lỡ ngược thứ tự: **Online > Reset Warm** rồi F5.
5. Khi PLC đang chạy, AxisSim khóa các nút thêm, sửa và xóa trục, vì số slave thay đổi sẽ làm master báo lỗi.

Không chạy cùng lúc với bản AxisSim cũ trên cùng một card mạng.

## Giới hạn

- Windows không phải hệ thời gian thực. Dùng để thử logic và chuyển động, không dùng để đánh giá độ chính xác của máy thật.
- Không mô phỏng EoE, FoE, Safety (FSoE), Hot Connect.
- Vendor ID trong ESI là số thử nghiệm, không phải số do ETG cấp.

## Biên dịch

```
cargo test
cargo build --release
```

Tạo bộ cài Windows trên Linux (cần `mingw-w64`, `nsis` và target `x86_64-pc-windows-gnu` của Rust): `installer/build.sh`. File ra ở `dist/`.

Dòng lệnh: `--list` liệt kê card mạng, `--adapter ID --test N` thử liên kết, `--headless` chạy không cửa sổ, `--esi FILE` ghi file ESI, `--config FILE` chọn file cài đặt, `--codesys FOLDER` ghi lại các file CODESYS của năm máy ở mục trên theo bảng khai báo trong `src/cell`.

Chữ trong giao diện dùng phông Noto Sans (giấy phép SIL OFL, xem `assets/OFL.txt`).
