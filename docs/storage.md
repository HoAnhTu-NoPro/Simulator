# Kho tự động AS/RS

![Kho tự động đang cất và lấy thùng](storage.png)

Cẩu xếp dỡ chạy trên ray giữa hai dãy kệ và cất, lấy thùng nhựa 400 x 600 x 220 mm bằng càng co duỗi. Dãy kệ cao có 10 cột và 6 tầng, dãy kệ thấp phía trước có 8 cột và 2 tầng, tổng cộng 76 ô. Thùng vào kho bằng băng nhập và ra bằng băng xuất, cả hai nằm ở đầu trái của kho. Trục X và trục Z chạy cùng lúc, càng chỉ thò ra khi cả hai đã đứng yên.

Chương trình tự giữ sơ đồ kho. Thùng mới vào ô trống có đường đi ngắn nhất. Khi số thùng của một loại nhiều hơn mức giữ lại, thùng nhập sớm nhất của loại đó được lấy ra. Nếu vừa có thùng nhập vừa có thùng phải xuất thì cẩu cất một thùng rồi lấy một thùng ngay trong chuyến đó.

- **Tự chạy:** bấm **Chạy**, máy chạy cả chu trình mà không cần PLC. Với cài đặt mặc định, kho đủ hàng và thùng đầu tiên ra sau khoảng 2 phút, từ đó khoảng 14 giây có một thùng vào và một thùng ra. **Tay:** bật tắt từng tín hiệu ra và chạy từng trục.
- **Tồn kho giữ lại:** số thùng giữ lại của loại A (đỏ), B (lục) và C (lam), từ 0 đến 24 thùng mỗi loại. Giảm số này thì cẩu lấy bớt thùng ra.
- **Nhịp:** bao lâu có người đặt một thùng lên băng nhập, và bao lâu có người lấy thùng ở cuối băng xuất. PLC không nhận hai số này.
- **Tốc độ:** tốc độ và gia tốc của X, Z và càng.
- **Vị trí ô:** X của cột 1, bước cột, Z đáy thùng tầng 1, bước tầng, Z đáy thùng trên băng và tầm thò của càng. Có thể chọn **Tay**, chạy trục tới chỗ cần rồi bấm nút **Lấy** của ô đó. Khi dạy Z, mặt càng phải ngang đáy thùng. Dạy tầm thò ở phía kệ cao, vì số này là số dương. Trong lúc chạy, càng vào thấp hơn đáy thùng 25 mm và nâng thùng cao hơn đáy ô 30 mm.
- **Dọn máy:** lấy hết thùng ra khỏi kho, cẩu và băng tải. Sau đó bấm **Xóa lỗi** rồi **Chạy**, chương trình bắt đầu với sơ đồ trống.

## Trục servo của kho AS/RS

| Trục | Tên trong CODESYS | Hành trình | Điểm 0 | Tốc độ tối đa |
|---|---|---|---|---|
| X dọc lối đi | `Truc_X` | 5200 mm, từ -450 đến 4750 | Giữa cột 1, cũng là giữa băng nhập | 3000 mm/s |
| Z nâng hạ | `Truc_Z` | 2200 mm, từ 0 đến 2200, dương là đi lên | Mặt càng cách sàn 300 mm | 1500 mm/s |
| Càng | `Truc_Cang` | 1500 mm, từ -750 đến 750 | Càng ở giữa bàn nâng, dương là thò vào kệ cao | 2000 mm/s |

Encoder tuyệt đối nên không cần về home.

## Tín hiệu của kho AS/RS

| Module | Kênh | Tín hiệu |
|---|---|---|
| `IO_Nhap` | DI 1 | Thùng cuối băng nhập 1 |
| `IO_Nhap` | DI 2 | Thùng ở điểm lấy |
| `IO_Nhap` | DI 3, DI 4 | Mã loại hàng, 1 là A, 2 là B, 3 là C, 0 là không đọc được |
| `IO_Nhap` | DO 1, DO 2 | Băng nhập 1, băng nhập 2 (điểm lấy) |
| `IO_Xuat` | DI 1 | Thùng ở chỗ đặt |
| `IO_Xuat` | DI 2 | Thùng qua băng xuất 2 |
| `IO_Xuat` | DI 3 | Thùng ở cuối băng xuất |
| `IO_Xuat` | DO 1, DO 2 | Băng xuất 1 (chỗ đặt), băng xuất 2 |
| `IO_Cau` | DI 1 | Có thùng trên càng |
| `IO_Cau` | DI 2 | Càng ở giữa |
| `IO_Cau` | DI 3 | Không có gì nhô khỏi bàn nâng |
| `IO_Cau` | DI 4, DI 5 | Mắt thần dò ô, bên kệ cao và bên kệ thấp |
| `IO_Cau` | DI 6 | Đúng tâm cột |
| `IO_Cau` | DI 7, DI 8 | Đúng tầng với càng dưới đáy thùng, đúng tầng với càng trên đáy ô |
| `IO_Cau` | DO 1 | Đèn báo cẩu chạy |

Các slave theo thứ tự: 1 đến 3 là ba trục `AXISSIM-L1`, 4 là tủ điều khiển `AXISSIM-ASR`, 5 đến 7 là `IO_Nhap`, `IO_Xuat` và `IO_Cau` (`AXISSIM-IO16`).

## Kiểm tra sơ đồ với thực tế

Trước khi đưa thùng vào, mắt thần trên bàn nâng phải thấy ô trống. Trước khi lấy, nó phải thấy thùng, và sau khi cất nó cũng phải thấy thùng. Nếu thực tế khác sơ đồ, cẩu chạy tới tấm thử màu vàng ở đầu trái: ở độ cao của tấm thử hai mắt thần phải thấy, cao hơn 150 mm thì phải không thấy gì. Mắt thần tốt thì cẩu quay lại nhìn ô đó lần nữa rồi mới sửa sơ đồ và tăng số **Sai lệch**. Mắt thần hỏng thì máy dừng, sơ đồ giữ nguyên.

Thùng mà chương trình không biết từ đâu tới, và thùng không đọc được mã, được đưa ra băng xuất trước các thùng khác. Nhờ vậy chương trình mới khởi động trong một kho đang có hàng vẫn chạy được: nó gặp thùng nào không có trong sơ đồ thì đưa thùng đó ra.

## Sự cố để thử

- **Kẹt băng nhập:** thùng mắc giữa hai đoạn băng nhập, lỗi 30.
- **Không ai lấy thùng ra:** băng xuất đầy, cẩu vẫn cất thùng thêm một lúc. Sau 60 giây báo lỗi 40.
- **Hỏng cảm biến càng ở giữa:** cẩu không chạy khi chưa chắc càng đã về, lỗi 20.
- **Thùng trượt trên càng:** thùng nhô ra khỏi bàn nâng, lỗi 26. Tắt sự cố, bấm **Chỉnh thùng trên càng**, **Xóa lỗi** rồi **Chạy**.
- **Mắt thần dò ô bị mù** hoặc **bị kẹt:** lỗi 27 hoặc 28 ở chỗ thử mắt thần.
- **Hỏng cảm biến thùng trên càng:** lỗi 23 khi vừa nâng, hoặc 25 khi đang mang thùng.
- **Hỏng mắt thần điểm lấy:** lỗi 30.
- **Không đọc được mã:** thùng đi thẳng từ băng nhập ra băng xuất, máy không dừng.
- **Hết thùng nhập:** cẩu xuất nốt phần thừa rồi chờ ở băng nhập.
- **Đặt một thùng vào ô bất kỳ** và **Lấy trộm một thùng:** chương trình phát hiện khi cẩu tới ô đó.
- Lỗi drive, đứt cáp trước từng trục hoặc từng module I/O.

**Va chạm** khi chạy tay hoặc khi chương trình PLC sai: cẩu hay bàn nâng chạy khi càng còn thò ra, càng đâm vào cột, thanh ngang hoặc thùng, đưa thùng vào ô đã có thùng, nâng khi càng chưa vào giữa thùng, hạ thùng khi chưa vào hết ô, thùng nhô ra đâm vào kệ. Máy dừng và báo lý do. Bấm **Dọn máy**, **Xóa lỗi** rồi **Chạy** lại, càng tự thu về giữa trước. Nhập sai vị trí cột hoặc tầng trong cài đặt thì không gây va chạm, vì máy dừng với lỗi 12 hoặc 22 trước khi càng thò ra.

## Mã lỗi

| Mã | Ý nghĩa |
|---|---|
| 1 | Dừng khẩn cấp |
| 2 | Va chạm |
| 3 | Một trục servo chưa sẵn sàng hoặc báo lỗi |
| 4 | Mất kết nối với một module I/O (chỉ PLC báo) |
| 10 | Cẩu đứng yên mà không tới được vị trí cần tới |
| 12 | Vị trí cột hoặc tầng trong cài đặt vượt hành trình |
| 20 | Càng chưa ở giữa hoặc hỏng cảm biến càng ở giữa |
| 21 | Càng đã thò ra mà cảm biến vẫn báo càng ở giữa |
| 22 | Cẩu không đứng đúng ô |
| 23 | Đã nâng mà không thấy thùng trên càng. Lần chạy sau cẩu hạ lại rồi làm lại |
| 24 | Càng phải trống mà cảm biến vẫn báo có thùng |
| 25 | Mất tín hiệu thùng trên càng khi đang mang thùng |
| 26 | Thùng hoặc càng nhô ra khỏi bàn nâng |
| 27 | Mắt thần dò ô không thấy tấm thử |
| 28 | Mắt thần dò ô vẫn báo có thùng ở chỗ trống |
| 30 | Thùng không tới điểm lấy |
| 31 | Đã lấy thùng đi mà mắt thần điểm lấy vẫn báo có thùng |
| 40 | Băng xuất đầy quá lâu |
| 41 | Thùng không rời chỗ đặt trên băng xuất |
| 42 | Đã đặt thùng lên băng xuất mà mắt thần không thấy |

Sau mỗi lỗi, sửa nguyên nhân, bấm **Xóa lỗi** rồi **Chạy**. Máy làm tiếp từ bước đang dở và không mất thùng nào trong sơ đồ.

## Chương trình CODESYS của kho AS/RS

- `ST_VaoStorage`, `ST_RaStorage`, `ST_CongThucStorage`, `ST_TrangThaiStorage`, `GVL_Storage`, `FB_Storage` (chu trình và sơ đồ kho), `PLC_STORAGE` (chạy ba trục), cùng `FB_TrucTay`, `ST_LenhTay`, `ST_TrangThaiTay`. Gọi `PLC_STORAGE` trong EtherCAT_Task.
- Script tạo sẵn project: chạy `01_cai_esi.py` rồi `05_tao_storage.py` trong `codesys/tao-project/`. Cài lại `AxisSim.xml` để CODESYS có slave `AXISSIM-ASR`.
- Sơ đồ kho nằm trong hai mảng `aLoai` và `aSo` của `FB_Storage`. Hai mảng này không lưu qua mất điện, nên sau khi PLC khởi động lại, thùng còn trong kệ được coi là thùng lạ và được đưa ra dần khi cẩu gặp.

`FB_Storage` đã được so từng chu kỳ với chu trình trong AxisSim bằng bộ dịch ST của bộ kiểm thử, đủ mọi bước và mọi mã lỗi trừ mã 4, có dừng giữa chừng, sự cố và lệnh tới trễ 3 đến 10 chu kỳ. Chương trình này và script tạo project **chưa chạy trên CODESYS thật**.
