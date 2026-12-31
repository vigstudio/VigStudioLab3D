# VigStudio Lab 3D Printer: hướng dẫn chi tiết

[← README tiếng Việt](../README.vi.md)

Mở từ trình đơn ứng dụng Linux hoặc chạy `./desktop/target/release/vigstudio-lab`. Bản Tauri dùng WebKitGTK của hệ thống và Three.js đóng gói cục bộ. Các phép tính lõi của bộ cắt viết bằng [Blood](https://github.com/jkindrix/blood). Rust giữ phần đọc tệp, giao diện và xuất G-code. Không cần chạy Bambu Studio. Lõi cắt lớp nằm trong `src/`, ứng dụng nằm trong `desktop/`.

## Quy trình

Mở tệp, bấm **Cắt lớp**, bấm **In**. Các bước chỉnh sửa ở giữa đều tùy chọn. Tệp vừa mở nằm ngay trên bàn PEI. Thanh công cụ ở trên, bảng thuộc tính bên phải, tọa độ con trỏ và kích thước ở thanh trạng thái.

| Công cụ | Phím | Cách dùng |
|---|---|---|
| Chọn / Dời | V | Kéo mẫu. Phím mũi tên dời 1 mm, giữ Shift dời 10 mm |
| Xoay | R | Kéo vòng màu, từng 5° |
| Đổi cỡ | S | Kéo ô vuông. **Khóa tỉ lệ** đổi cả ba trục |
| Đặt mặt | F | Bấm mặt muốn úp xuống bàn |
| Đắp / Khoét | E | Bấm mặt mẫu để đặt hộp, trụ, cầu, nón hoặc giữ chuột vẽ tay một vòng. Enter áp dụng, Esc bỏ |
| Tô màu | P | Kéo trên mẫu. Shift + kéo để xoay góc nhìn |

Ctrl + Z và Ctrl + Y hoàn tác hoặc làm lại nhiều bước, gồm cả sửa hình khối và tô màu. Ctrl + D nhân bản, Delete xóa, phím 0 vừa khung. Mọi thao tác làm trên bản sao.

**Thư viện** có 32 mẫu STL từ NASA, Prusa và RainnWorks. Mẫu tải về nằm trong `~/.local/share/vigstudio-lab/models`. Nếu mẫu quá nhỏ hoặc quá lớn, ứng dụng đề nghị đổi cỡ vì tệp có thể dùng đơn vị khác.

## Máy in

![Trang máy in](images/printer.png)

**Cùng mạng Wi-Fi, không cần Internet.** Trên A1, bật **Chỉ LAN**, tắt mở lại máy, rồi bật **Chế độ nhà phát triển**. Trong ứng dụng, mở **Máy in**, dò máy hoặc nhập IP, số sê-ri và mã truy cập. Sau đó xem trạng thái, camera, nhiệt độ, AMS Lite, tạm dừng, dừng, di chuyển đầu in và gửi bản in. Khi bật Chỉ LAN, Bambu Handy và in qua đám mây không dùng được với máy đó.

**Tài khoản Bambu.** Bambu không cho phần mềm ngoài gửi lệnh in qua đám mây. Nút **Mở trong Bambu Studio** chuyển hình khối của tấm sang đó để đăng nhập, cắt lớp lại và gửi in. Bambu Studio không nhận màu và thông số từ phần mềm khác.

Mã truy cập lưu trong `~/.config/vigstudio-lab/printer.json`, chỉ tài khoản của bạn đọc được. Lần kết nối đầu ghi nhớ chứng chỉ của máy in. Nếu chứng chỉ đổi, ứng dụng từ chối kết nối cho đến khi bạn chọn **Quên máy**.

Phần này mới thử với máy giả lập, chưa thử trên A1 thật.

## Kiểm tra bản in

1. Mở STL hoặc 3MF. Dùng **Lưu** để ghi bản sao, tệp gốc giữ nguyên.
2. Vào **Giá đỡ**, xem mặt nhô và chọn Dễ tháo, Mịn mặt đáy, Ít hao nhựa hoặc Chắc chắn. Chọn kiểu cây để chỉnh riêng thân và nhánh. Các nhóm khác gồm vùng cần đỡ, khe hở, lớp tiếp xúc, cấu trúc, tốc độ và khe nhựa. Nút **?** giải thích tác dụng của từng mục có hướng dẫn. Dùng **Cắt và xem riêng giá đỡ** để kiểm tra.
3. **Xem lớp** dựng mọi đường đùn thành khối 3D. Kéo thanh dọc bên phải (hoặc ↑ ↓) để cắt ngang mẫu và nhìn vào thành, ruột. Kéo thanh dưới đáy để mẫu mọc dần từ dưới lên hoặc rút ngược xuống; **In lên** và **Lùi xuống** (phím cách) tự chạy hai chiều. Phím ← → đi từng đoạn trong lớp. Bảng bên phải bật tắt từng loại đường, đổi sang màu AMS hoặc chỉ hiện một lớp. **Mặt cắt 2D** vẽ phẳng một lớp; bản in quá 16 triệu đoạn chỉ xem được kiểu này.
   **Xem trực tiếp**: ở các tab Thông số, Giá đỡ và Nâng cao, khung nhìn hiện luôn đường in và tự cắt lại sau mỗi lần đổi, giữ góc nhìn và độ cao đang xem. Mẫu lớn mất vài giây, trong lúc đó hình cũ vẫn ở lại và nút In tạm khóa. Bỏ chọn **Xem trực tiếp** nếu muốn tự bấm Cắt lớp.
4. **Mô phỏng** dựng thành phẩm từ đường đùn. Dùng phím cách để phát hoặc dừng, kéo thanh tiến độ để xem một đoạn. Tốc độ phát dựa trên chiều dài đường đùn, không tính thời gian gia nhiệt, di chuyển không đùn và đổi nhựa.

![Xem lớp 3D](images/layers.png)

## Chọn giá đỡ

![Bảng giá đỡ](images/live-supports.png)

- **Dễ tháo** dùng cây hữu cơ, một lớp tiếp xúc với đường thẳng. Thử trước trên vùng cong nhỏ.
- **Mịn mặt đáy** dùng kiểu ôm sát với ba lớp tiếp xúc đan xen. Đỡ mặt phẳng dày hơn có thể làm tăng lực tháo.
- **Ít hao nhựa** gom nhánh cây mảnh sớm hơn. **Chắc chắn** tăng đường kính thân và mật độ nhánh.
- Chọn **Cây lai** để đặt cột dưới phần nhô phẳng rộng và dùng cây ở phần còn lại. **Lưới chắc** mở rộng chân và đan chéo nền.
- Trong **Xem lớp**, chỉ để lại **Mặt tiếp xúc** để xem vị trí cần gỡ. Khe trên được làm tròn theo số lớp. Nếu dùng cùng vật liệu và khe bằng 0, giá có thể dính vào mẫu.

Các cấu hình là điểm khởi đầu của VigStudio. Xem [nguyên tắc chọn kiểu đỡ và khoảng hở của Prusa](https://help.prusa3d.com/article/support-material_1698) và [mô tả kiểu dữ liệu của Bambu Studio](https://github.com/bambulab/BambuStudio/blob/master/src/libslic3r/PrintConfig.cpp).

## Chỉnh thông số

Mở tab **Nâng cao**. Chọn tab Chất lượng, Độ bền, Tốc độ, Giá đỡ, Vật liệu, Làm mát, Máy in, Khác hoặc Mọi nhóm. Các phím mũi tên chuyển tab khi đang chọn nhóm. Bộ lọc **Đang dùng** liệt kê các thông số mà engine có xử lý. Tìm theo nhãn tiếng Việt không dấu hoặc tên khóa. Đổi nhóm để giới hạn kết quả. **Đã sửa** so sánh với lúc mở dự án. **Đặt lại** chỉ phục hồi mục được chọn. Mỗi giá trị trong danh sách có ô riêng. Số khe phụ thuộc cấu hình tệp. Trường văn bản như G-code và ghi chú vẫn là văn bản.

![Các tab cài đặt](images/settings.png)

## Tách mẫu và tạo ngàm

Chọn vật thể, bấm **Tách mẫu…**, chọn kiểu tách rồi bấm **Phân tích và tách thử**.

- **Theo hình dáng** ưu tiên giữ riêng 2–7 khối đã rời nhau. Với một khối cao, phần mềm tìm dấu hiệu tượng đứng. Nếu chưa nhận ra, phần mềm tìm chỗ thắt, rồi mới tách theo trục. Với mẫu dẹt, hướng in ban đầu giữ đáy gốc.
- **Tượng người đứng** yêu cầu hai chân phân biệt được, phần vai nhô và chỗ thắt ở cổ. Đặt tượng đứng theo Z, mặt nhìn về −Y. Trái và phải tính theo nhân vật. Chế độ này dừng và báo nguyên nhân nếu không tìm được cấu trúc phù hợp.
- **Theo trục** cho phép chọn 2–6 mảnh và tự đặt thông số mặt cắt.

### Tượng người

Bộ tách đo 100 tiết diện theo chiều cao, tìm đế, chân, vùng eo, vai và cổ. Hai tay tách theo hướng ngang. Khi thấy rãnh lặp lại giữa bàn tay và vật đang cầm, phần mềm thử bẻ đường cắt theo rãnh đó. Đầu, thân, hai tay và hai chân có tên riêng. Nếu tìm được đế, đế là mảnh thứ bảy. Mỗi mối có một chốt. Chốt từ đế có thể ngắn hơn để tránh chạm chốt trên chân.

Kéo **Tách rời để xem** để kiểm tra, nhất là bàn tay, phụ kiện và mép áo. Nếu tượng nghiêng, hai chân liền nhau hoặc phụ kiện che mất khớp, thử chỉnh lại hướng hoặc chọn **Theo trục**. Đây là nhận dạng dựa trên hình học, có thể cắt qua trang phục hoặc để một phần bàn tay trên thân.

![Tách mẫu tại cổ](images/split.png)

### Nam châm

Ở ô **Kiểu mối ghép**, chọn **Chốt + nam châm** hoặc **Chỉ nam châm**, rồi chọn cỡ có sẵn hoặc **Cỡ khác…**. Mỗi vị trí cần hai nam châm. Hai hốc nằm đồng trục trên hai mặt ghép, mỗi hốc sâu hơn nam châm 0,15 mm để có chỗ cho keo.

- **Cực:** dán mặt có 1 khía với cực N hướng ra ngoài, mặt có 2 khía với cực S hướng ra ngoài.
- **Độ khít:** bấm **Thêm miếng thử độ khít**. Năm lỗ trên miếng rộng hơn nam châm 0,05 · 0,1 · 0,15 · 0,2 · 0,3 mm, đánh dấu bằng 1–5 khía ở cạnh trước. Nhập số của lỗ vừa nhất vào **Lỗ rộng hơn nam châm**.
- **Tượng người** dùng tối đa một nam châm mỗi mối. Mối quá hẹp cho cả hai sẽ chỉ có chốt và được ghi rõ. Khi đó thử nam châm nhỏ hơn hoặc **Chỉ nam châm**. Nam châm đơn không giữ hướng xoay của mảnh.
- **Giá đỡ:** ứng dụng bật **Không đỡ trần ngắn** để không sinh giá đỡ trong hốc. Mục này bỏ giá đỡ dưới các trần kín tối đa 10 mm. Nam châm lớn hơn vẫn có thể cần gỡ giá đỡ.

### Tách tại chỗ thắt

Chọn **Tại chỗ thắt** cho thú, nhân vật tạo dáng hoặc mẫu không đứng thẳng. Bộ tách tìm nơi một mặt cắt nhỏ giải phóng một phần lớn, như cổ, tay, đuôi hoặc mắt cá, rồi cắt đúng tại đó theo góc nghiêng của chi tiết.

- **Tối đa số mảnh** lấy các chỗ thắt rõ nhất trước. Ít chỗ thắt hơn thì ra ít mảnh hơn.
- Mặt cắt chỉ đi qua chi tiết đang tách. Chi tiết khác nằm trên cùng mặt phẳng vẫn nguyên.
- Mỗi mối có tối đa một chốt và một nam châm. Chỗ hẹp dùng chốt 3, 2,5 hoặc 2 mm; hẹp nữa thì bỏ qua.
- Phần nối với thân ở hai nơi, như hai tay cùng cầm một thanh kiếm, được giữ nguyên. Sợi mảnh dưới 3,2 mm² như tóc có thể bị cắt theo; ứng dụng báo để bạn dán lại.
- Các vỏ chồng lên nhau được hợp thành một khối trước khi cắt. Mẫu khớp động gồm nhiều khối rời thì không cắt, cứ in liền.
- Mảnh không có mặt đặt vững vẫn được giữ, kèm cảnh báo phải dựa vào giá đỡ.

**Theo hình dáng** cũng thử cách này khi không nhận ra tượng đứng, trừ mẫu dẹt và khi có mảnh lớn hơn 250 mm. Mã nằm ở `blood/neck.blood` và `desktop/src/limbs.rs`.

### Tách theo trục

1. Chọn X, Y, Z hoặc tự động theo trục dài nhất.
2. Chọn 1–4 chốt tròn hoặc lục giác mỗi mối. Đường kính tính qua hai đỉnh đối diện. Độ rơ áp dụng mỗi bên. Với chốt tròn 4 mm và độ rơ 0,2 mm, đường kính lỗ là 4,4 mm.
3. Bật **Giấu đường ghép theo nếp** và bấm **Phân tích và tách thử**. Bộ tách xét tối đa 41 cao độ. Nó dùng chỗ thắt, cạnh lõm và ranh giới màu để tìm nếp. Vùng đặt chốt được giữ phẳng. Nếu các phương án cong không đạt kiểm tra hình học, ứng dụng thử lại mặt phẳng và ghi rõ loại đường ghép. Có thể dịch vị trí dự kiến đến 20% chiều dài một mảnh.
4. **Tự tìm hướng ít giá đỡ** xét tối đa 38 hướng từ các trục và mặt bao lồi, sàng lọc theo bề mặt tiếp xúc và phần nhô, sau đó cắt thử tối đa 4 hướng cho mỗi mảnh. Ưu tiên ít lớp lỗi rồi mới so chiều dài đường giá đỡ. Không bảo đảm tìm tối ưu toàn cục. **So sánh thêm cây mảnh** thử khoảng cách nhánh 5,5 mm. Tổng đường đỡ ban đầu tính trên cùng mảnh vừa tách, trước khi thử hướng và cấu hình mới. Kéo **Tách rời để xem** về 0 để xem đường ghép, kéo ra để soi chốt.

5. Ứng dụng ước lượng trọng tâm với giả thiết vật liệu đồng nhất, so hình chiếu với bao lồi của tiết diện đáy và dò các vùng bắt đầu in thiếu điểm đỡ. Đây là kiểm tra hình học gần đúng theo lưới và đường đùn. Nó chưa mô phỏng độ bám, độ võng, co ngót, độ cứng hay ma sát của khớp.
6. Tùy chọn **Thử giá ôm sát nếu thiếu đỡ** cắt thử lại với góc 50° khi phát hiện đảo in thiếu đỡ. Nếu giảm được số lớp bị báo, ứng dụng sẽ hiển thị thay đổi và dùng cấu hình mới khi lưu mảnh đó. Tắt tùy chọn trước khi phân tích để giữ nguyên cấu hình ban đầu.
7. Chọn **Lưu từng mảnh 3MF** và chọn thư mục cha. Phần mềm tạo thư mục mới, giữ màu mặt gốc theo dữ liệu AMS của VigStudio. Mặt cắt, chốt và hốc nam châm dùng màu chính của mảnh. Mở từng mảnh để kiểm tra lớp trước khi xuất. Bản tách tạm thời được bỏ khi chuyển tab. Mẫu ban đầu vẫn được giữ.

Khi tách theo trục, các mặt ghép cong hoặc phẳng dùng chung một hướng lắp với chốt định vị liền thân. Chưa có ngàm đàn hồi tự khóa hoặc tính độ bền cơ học. Cần in thử mối ghép để kiểm tra dung sai.

## Xếp nhiều tấm PEI

![Các mảnh trên bàn PEI](images/plates.png)

Sau khi tách, bấm **Đưa … mảnh lên bàn PEI**. Mỗi tấm 256 × 256 mm là một lượt in. Dùng **+** để thêm tấm, kéo vật thể sang tấm khác hoặc chọn ở ô **Tấm in**. **Tự xếp** chừa 8 mm giữa các khung bao. **Lưu**, **Cắt lớp** và **In** áp dụng cho tấm đang chọn. Ctrl + Z lấy lại mẫu nguyên khối.

### Tô màu tự động

**Tệp có sẵn màu.** Mở OBJ hoặc GLB, ứng dụng đọc màu từ ảnh, vật liệu hoặc đỉnh rồi gom về tối đa bốn khe nhựa. Khe 1 là màu chiếm nhiều nhất. Bấm ô màu trong **Màu nhựa trong AMS** để chỉnh theo cuộn nhựa bạn có.

- Giữ `.mtl` và ảnh cạnh tệp `.obj`; thiếu chúng thì mẫu vẫn mở được nhưng không có màu.
- Mẫu ít mặt có ảnh màu được chia nhỏ để giữ đường viền. Vệt màu nhỏ hơn khoảng 0,6% cạnh dài nhất bị bỏ.
- Khi thêm tệp vào dự án đang mở, màu của tệp được ghép vào khe gần giống nhất.
- Chưa đọc được GLB nén Draco hoặc Meshopt, và ảnh WebP.

**Đổ màu.** Trong **Tô màu**, chọn **Đổ màu** rồi bấm vào mẫu. Màu lan tới nếp gấp sắc hơn góc đã chọn hoặc tới viền màu khác. Mặc định 60°; giảm nếu lan quá rộng, kéo hết sang phải để bỏ qua nếp gấp.

Mã nằm ở `blood/paint.blood` và `desktop/src/import.rs`.

### Chỉnh dáng

Bấm **Chỉnh dáng** (phím D) để đổi tư thế mà không cần khung xương.

- **Kéo** một chỗ trên mẫu, như bàn tay, đầu hoặc đuôi, để uốn phần đó theo chuột.
- **Bấm một cái** để đặt ghim xanh, giữ yên chỗ đó. Ghim cam là chỗ đã kéo.
- **Xoay** hiện vòng màu quanh ghim đang chọn, dùng để quay đầu hoặc cổ tay.
- **Vùng uốn** là khoảng cách tính dọc theo thân mẫu từ ghim đã kéo. Ngoài vùng này mẫu không động. Kéo hết sang phải để uốn cả mẫu.
- **Cỡ ghim** là phần quanh ghim giữ cứng nguyên dạng. Khi quay đầu, tăng cỡ ghim cho trùm gần hết đầu.
- **Áp dụng** hoặc Enter để giữ dáng, Esc để bỏ. Ctrl + Z lùi từng bước đặt ghim. Chưa áp dụng thì chưa cắt lớp hay lưu được.

Mẫu được chia thành khoảng 12 nghìn ô; mỗi ô xoay tự do nhưng chống giãn, bề mặt chi tiết đi theo các ô. Hai chi tiết cách nhau chưa tới một hai ô có thể kéo theo nhau. Kéo tay xuyên vào thân thì hai phần chồng lên nhau, ứng dụng không tự chặn. Đổi dáng xong nên kiểm tra lại giá đỡ.

Mã nằm ở `blood/pose.blood`, `desktop/src/bend.rs` và `desktop/pose.js`.

### Vá lưới

Khi mở tệp, ứng dụng kiểm tra lưới. Nếu có lỗi, tab **Vật thể** ghi rõ số lỗ hở, mặt ngược, khối lộn trong ra ngoài và cạnh chung quá hai mặt.

- **Vá lưới** nối các đỉnh sát nhau, bỏ mặt thừa, lật mặt ngược và bít lỗ. Mặt lành giữ nguyên hình và màu.
- **Dựng lại khối** hiện khi phần phải tự thêm vượt 2% bề mặt. Cách này bọc một vỏ kín quanh mẫu, nên tấm mỏng không bề dày cũng in được. Lưới dựng có 224 ô theo cạnh dài nhất. Chi tiết nhỏ hơn một ô sẽ mất, mặt ngoài dày thêm 0,6 ô, khoang rỗng bên trong bị lấp, khe hẹp hơn 5 ô bị dính. Đừng dùng cho mẫu có khớp cử động.

Cả hai đều hoàn tác được bằng Ctrl + Z. Tệp gốc không bị sửa. Mã nằm ở `blood/mend.blood` và `desktop/src/mend.rs`.

### Xếp theo màu

Bấm **Xếp theo màu** để mỗi tấm chỉ dùng một màu nhựa. Vật nhiều màu gom chung vào tấm riêng, vì một lần đổi nhựa ở mỗi lớp dùng được cho cả tấm.

Nếu một mảnh có màu chính và tối đa 25% màu khác, ứng dụng liệt kê để bạn chọn mảnh nào in hẳn bằng màu chính. Không chọn thì màu đã tô giữ nguyên. Sau khi gộp, bấm **Đã tô** ở ô Khe nhựa để lấy lại màu của một mảnh, hoặc Ctrl + Z để hoàn tác tất cả.

Giá đỡ để **Mặc định** dùng nhựa đang in ở lớp đó, nên không thêm lần đổi khe. Chọn một khe trong tab Giá đỡ nếu cần nhựa đỡ riêng.

## Giới hạn

Trong 647 mục đã đặt tên tiếng Việt, bộ cắt và trình xuất khai báo sử dụng 135 mục. Những mục còn lại chỉ lưu trong cấu hình. Gợi ý giá đỡ dựa trên hình học và cần được kiểm tra trên từng mẫu.

G-code Bambu A1 và đổi khe AMS Lite đang thử nghiệm với cấu hình đầu phun 0,4 mm và PLA. Chưa kiểm chứng trên máy thật. Không dùng kết quả mô phỏng để xác nhận an toàn cơ khí hoặc độ bám lớp.

## Phần viết bằng Blood

| Tệp | Nội dung |
|---|---|
| `blood/engine.blood` | Đọc STL nhị phân, giao tuyến, chia lớp, mặt nhô, xoay mẫu, kiểm tra khổ và khoảng cách trên PEI, lượng đùn, lượng xả, biên dạng chỉnh hình |
| `blood/slicer.blood` | Quét tiết diện, tìm đảo, mặt đặc, chiếu và mở chân giá đỡ, nhận trần ngắn không cần đỡ, vẽ và tỉa nhánh cây, cột neo, dò vùng treo, gán màu mặt, đường ruột, gyroid |
| `blood/route.blood` | Nối đường viền, nối gyroid, chọn hướng đi của nhánh cây |
| `blood/motion.blood` | Dòng lệnh G-code cho từng đoạn in, ước lượng nhựa và chi phí |
| `blood/split.blood` | Phép đo và chọn mặt cắt khi tách mẫu, tìm hướng đặt |
| `blood/digest.blood` | MD5 cho gói gửi máy in |
| `blood/plan.blood` | Chia tam giác theo lớp, màu tường theo mặt đã tô, viền giá đỡ, cột đỡ cho đảo mới, dò vùng treo, chọn khe AMS và thứ tự in, G-code mô phỏng, kiểm tra và cộng dồn theo lớp, dữ liệu cho màn xem trước |
| `blood/shape.blood` | Khung bao, kiểm tra lưới, dời, xoay, co giãn, gộp đỉnh trùng, tìm mặt đặt, chọn độ cao và chấm điểm mặt cắt, dò nếp gấp, nhận diện cổ, vai, hông của tượng |
| `src/blood.rs`, `desktop/src/geometry.rs` | Cầu nối. Kiểm tra kích thước mọi bộ đệm trước khi gọi Blood |

Vẫn dùng Rust hoặc C++: cửa sổ Tauri, đọc và ghi 3MF, kết nối máy in (TLS), điều phối các bước cắt lớp, đọc thông số và mẫu G-code của máy, offset và hợp đa giác (Clipper), khối ngàm và đắp khoét (Manifold). Blood chưa có thư viện cho các phần này. Giao diện viết bằng JavaScript.

`matches_rust_reference` so đường in với bản Rust cuối cùng theo từng bit, trên 10 cấu hình. Khi cố ý đổi thuật toán, hãy cập nhật các giá trị trong kiểm thử. Kiểm thử này đặt giá đỡ ở khe 1 như bản Rust. `digest_models` in dấu vân tay cho các tệp trong biến `VIG_MODELS`, dùng để so hai bản dựng. Hai số cuối là dấu vân tay đường in không tính khe và thứ tự, và số lần đổi khe.

Blood là trình biên dịch nghiên cứu. Bản hiện dùng ghi sai căn hàng bộ nhớ (`align 8` cho mọi kiểu), nên `blood/normalize.py` sửa mã LLVM trước khi tối ưu. Đừng bỏ bước này. Kernel dùng địa chỉ thô, không có kiểm tra vùng nhớ của Blood, nên mọi lời gọi phải đi qua `src/blood.rs`.

## Biên dịch và chạy thử

Trình biên dịch Blood và LLVM 18 nằm trong `~/.local/opt/vig-blood`. Đặt `BLOODC` nếu dùng vị trí khác.

Cần Rust, trình biên dịch C++, Git, CMake, Node.js, npm, GTK 3, WebKitGTK 4.1 và wmctrl cho kịch bản thử trên X11. Trên máy phát triển này, nếu thiếu tệp pkg-config nhưng đã có thư viện chạy, có thể dùng `python3 gtk-local.py` trong thư mục desktop.

```bash
cargo test --release
cd desktop
# Nếu máy chưa có CMake
command -v cmake || python3 -m pip install --target target/build-deps 'cmake<4'
npm ci
npm run build
for t in printer plates workspace; do node $t.test.js; done
./build-local.sh --locked
./test-one.sh "$PWD/../examples/bear.obj" --play
```

Dùng `test-one.sh` cho mỗi lần thử. Kịch bản yêu cầu đóng bản chạy từ cùng đường dẫn và dừng nếu cửa sổ cũ vẫn mở, chẳng hạn khi còn thay đổi chưa lưu. Dùng `--settings` để mở các tab hoặc `--split` để tự thử tách mẫu. Thay `--play` bằng `--preview` để xem lớp hoặc `--movie` để xem thành phẩm.
