# Chiết rót đóng nắp

![Máy chiết rót đóng nắp đang chạy](filler.png)

Dây chuyền rót nước vào chai và đóng nắp. Chai rỗng tới trên băng rót và dừng ở chặn ra, bốn chai đứng sát nhau dưới bốn vòi. Vòi hạ xuống sát đáy chai rồi dâng lên cùng mức nước trong lúc bơm đẩy, nên nước không tạo bọt. Sau đó bốn chai sang băng đóng nắp: mỗi chai tự lấy một nắp khi đi qua miệng máng, được kẹp lại, rồi đầu siết vặn nắp tới khi đủ lực. Ở trạm cuối, chai đứng trên cân. Chai đủ nước và có nắp chặt thì đi ra, chai lỗi bị tay gạt đẩy vào thùng đỏ.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. Với cài đặt mặc định, máy cho khoảng 31 chai đạt mỗi phút. **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Nước là nước thật:** quãng đường pít tông quyết định thể tích. Bốn xi lanh khác nhau một chút như máy thật, nên mỗi chai có lượng nước riêng và cân xét đúng lượng đó. Mức nước dâng theo hình dạng và chiều cao của chai.
- **Thùng chứa** 20 lít vơi dần khi bơm hút. Van cấp mở khi nước xuống dưới mức thấp và đóng khi thùng đầy.
- **Không có chai thì không rót:** vòi chỉ hạ khi bốn mắt thần đều thấy cổ chai. Nếu mất một chai khi vòi đang hạ, máy dừng ngay, trả nước còn trong bơm về thùng, và các chai rót dở của mẻ đó bị loại ở cân.
- **Va chạm:** nếu chương trình ra lệnh sai (chạy băng khi vòi còn trong cổ chai, đẩy bơm khi các van đều đóng, rót khi không có chai, rót tràn, hạ đầu siết quá sâu, kẹp khi chai chưa tới, rút tay gạt quá sớm...) máy dừng và báo lý do. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại.

## Ba trục servo

| Trục | Việc | Hành trình | Vị trí 0 | Tốc độ lớn nhất |
|---|---|---|---|---|
| `Truc_Bom` | Dầm kéo bốn pít tông, 1 mm là 2,83 ml mỗi chai | 300 mm | Pít tông ở đáy xi lanh, hết nước | 250 mm/s |
| `Truc_VoiRot` | Cầu mang bốn vòi, dương là đi xuống | 300 mm | Trên cùng, đầu vòi cao hơn mặt băng 290 mm | 1000 mm/s |
| `Truc_DauSiet` | Đầu siết nắp, dương là đi xuống | 300 mm | Trên cùng, đầu siết cao hơn mặt băng 330 mm | 1000 mm/s |

Cả ba trục dùng 10000 xung cho 1 mm, encoder tuyệt đối nên không cần về home.

## Mạng EtherCAT

| Slave | Thiết bị | Việc |
|---|---|---|
| 1 đến 3 | `AXISSIM-L1` | Bơm, vòi rót, đầu siết |
| 4 | `AXISSIM-FIL` | Tủ điều khiển: nút bấm, đèn, công thức, trạng thái |
| 5 | `AXISSIM-IO16` | `IO_Rot`: băng rót, mắt thần, hai chặn |
| 6 | `AXISSIM-IO16` | `IO_Bom`: van hút, van rót, thùng chứa, áp suất |
| 7 | `AXISSIM-IO16` | `IO_Nap`: băng đóng nắp, máng nắp, kẹp, động cơ siết |
| 8 | `AXISSIM-IO16` | `IO_Kiem`: cân, mắt soi nắp, tay gạt |

| Module | Tín hiệu vào | Tín hiệu ra |
|---|---|---|
| `IO_Rot` | Có thân chai ở cửa vào, có cổ chai ở cửa vào, chai dưới vòi 1 đến 4, chặn vào đã đóng, chặn ra đã đóng | Băng rót, mở chặn vào, mở chặn ra |
| `IO_Bom` | Van hút đã mở, van hút đã đóng, van rót đã mở, van rót đã đóng, thùng trên mức thấp, thùng đầy, áp suất bơm cao | Mở van hút, mở van rót, mở van cấp nước |
| `IO_Nap` | Hàng chờ đóng nắp đầy, có nắp ở miệng máng, chai dưới đầu siết, chặn trước đã đóng, chặn sau đã đóng, kẹp chai đã đóng, đủ lực siết | Băng đóng nắp, mở chặn trước, mở chặn sau, kẹp chai, động cơ siết |
| `IO_Kiem` | Chai trên cân, khối lượng đạt, nắp đạt, tay gạt đã rút, tay gạt đã ra hết | Mở chặn trạm kiểm, tay gạt chai lỗi |

Các chặn đóng khi không có tín hiệu ra. Vòi 1 là vòi gần cửa ra nhất.

## Công thức

- **Sản phẩm:** thể tích rót (50 đến 800 ml), chiều cao chai (150 đến 250 mm), hiệu chỉnh bơm (95 đến 105 %), khe vòi với đáy chai (5 đến 60 mm). Khe quá lớn thì nước rơi tạo bọt, bọt có thể trào khỏi miệng chai.
- **Tốc độ:** lưu lượng rót và hút, gia tốc bơm, tốc độ và gia tốc của vòi rót và đầu siết, tốc độ hai băng. Tốc độ dâng vòi khi rót không phải đặt, chương trình tính từ lưu lượng.
- **Nguồn chai và cân:** nhịp cấp chai, dung sai của cân, tỉ lệ nắp hỏng ren. Ba ô này không gửi xuống PLC.
- Đổi **thể tích** khi máy đang chạy thì có tác dụng từ mẻ hút kế tiếp. Các chai rót theo số cũ còn trên băng sẽ bị cân loại, và máy có thể dừng với lỗi 32.
- Đổi **chiều cao chai** thì phải dọn máy trước, vì mọi độ cao của vòi và đầu siết được tính theo nó. Nếu trong máy còn chai cũ, máy dừng với lỗi 18.

## Giả lập sự cố

- **Hết chai:** máy đứng chờ, không báo lỗi, và chạy tiếp khi có chai.
- **Tắc vòi 3:** áp suất tăng, máy rót xong mẻ rồi dừng với lỗi 14. Chai thiếu nước bị cân loại.
- **Hết nắp:** máy dùng hết nắp trong máng rồi dừng với lỗi 20.
- **Trượt ren nắp:** không đủ lực siết, chai bị loại vì nắp. Ba chai liên tiếp thì báo lỗi 22.
- **Mất nước cấp:** thùng cạn dần rồi máy dừng với lỗi 17. Với công thức mặc định, chỗ nước còn lại dùng được tối đa khoảng 40 giây.
- **Mất khí nén:** các chặn, kẹp, van hút, van rót và tay gạt đứng yên, trạm nào chờ quá lâu thì báo lỗi của trạm đó.
- **Hỏng mắt vòi 1:** chai đã xếp hàng mà không đủ bốn chai dưới vòi, lỗi 12 (lỗi 13 nếu mắt hỏng khi vòi đang hạ).
- **Hỏng mắt trạm kiểm:** chai đứng trên cân mà không ai thấy, lỗi 30. Các chai này vẫn được cân lần lượt khi mắt thần hoạt động lại.
- Nút **Chai kế tiếp bị đổ** cho một chai nằm ngang đi vào. Máy dừng với lỗi 11, bấm **Nhặt chai đổ** rồi chạy lại. Nút **Lấy mất chai dưới vòi 2** rút một chai ra bất cứ lúc nào.
- Lỗi drive và đứt cáp trước từng trục hoặc từng module I/O, như các máy khác.

## Mã lỗi

| Mã | Ý nghĩa |
|---|---|
| 1, 2, 3, 4 | Dừng khẩn cấp, va chạm, trục servo chưa sẵn sàng, mất kết nối với một module I/O |
| 10 | Thể tích rót lớn hơn sức chứa của chai |
| 11 | Có chai đổ ở cửa vào trạm rót |
| 12 | Chai đã xếp hàng mà không thấy đủ 4 chai dưới vòi |
| 13 | Mất chai dưới vòi khi vòi đang hạ |
| 14 | Áp suất bơm cao, có vòi rót bị tắc |
| 15, 16 | Quá thời gian ở trạm rót, ở bơm |
| 17 | Thùng chứa cạn mà nước cấp không vào |
| 18 | Chiều cao chai đã đổi khi trong máy còn chai cũ |
| 20 | Hết nắp trong máng |
| 21 | Quá thời gian ở trạm đóng nắp |
| 22 | Ba chai liên tiếp không siết đủ lực |
| 30 | Chai rời trạm đóng nắp mà không tới trạm kiểm tra |
| 31 | Quá thời gian ở trạm kiểm tra |
| 32 | Năm chai liên tiếp bị loại do cân |

## Chương trình CODESYS của máy chiết rót

- `ST_VaoFiller`, `ST_RaFiller`, `ST_CongThucFiller`, `ST_TrangThaiFiller`, `GVL_Filler`, `FB_Filler` (chu trình), `PLC_FILLER` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_FILLER` trong EtherCAT_Task. Tên ba trục SoftMotion: `Truc_Bom`, `Truc_VoiRot`, `Truc_DauSiet`.
- Script tạo sẵn project: chạy `01_cai_esi.py` rồi `06_tao_filler.py` trong `codesys/tao-project/`. Cài lại `AxisSim.xml` để CODESYS có slave `AXISSIM-FIL`.
- `FB_Filler` có bốn chu trình chạy song song: trạm rót, bơm, trạm đóng nắp và trạm kiểm tra. Khi rót, bơm và vòi nhận lệnh cùng một chu kỳ, với tốc độ và gia tốc theo cùng một tỉ lệ, nên lệnh tới trễ vài chu kỳ thì hai trục vẫn đi cùng nhau.
- Khi mất module I/O, máy dừng và chạy lại theo cùng cách với palletizer.

`FB_Filler` đã được so từng chu kỳ với chu trình trong AxisSim bằng một bộ dịch ST riêng, ở mọi bước, có dừng giữa chừng, sự cố, và lệnh tới trễ 6 chu kỳ. Chương trình này và script tạo project **chưa chạy trên CODESYS thật**.
