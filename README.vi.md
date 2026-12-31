# VigStudio Lab 3D Printer

[English](README.md) · **Tiếng Việt**

Phần mềm cắt lớp và chỉnh sửa mẫu 3D cho máy in Bambu Lab A1 dùng AMS Lite. Bạn mở mẫu, vá lưới, chỉnh dáng, tô màu, tách thành các mảnh có ngàm rồi cắt lớp, tất cả trong một cửa sổ. Ứng dụng chạy trên Linux và không cần Internet.

![VigStudio Lab với mẫu gấu bốn màu trên bàn in](docs/images/overview.png)

> [!WARNING]
> **Bản thử nghiệm.** G-code cho A1, đổi màu AMS Lite và phần kết nối máy in chưa được thử trên máy thật. Hãy đọc lại G-code và theo dõi sát bản in đầu tiên.

## Chức năng

### Chỉnh thông số, xem đường in ngay

Các tab **Thông số**, **Giá đỡ** và **Nâng cao** hiện đường in thật ngay cạnh bảng chỉnh. Đổi một mục là tấm in tự cắt lại phía sau, giữ nguyên góc nhìn và độ cao đang xem. Mẫu 240 nghìn mặt cập nhật trong khoảng một giây, mẫu một triệu mặt mất 7–9 giây.

Giá đỡ có các kiểu cây, cây mảnh, cây chắc, cây lai, ôm sát và lưới, kèm bốn cấu hình sẵn: Dễ tháo, Mịn mặt đáy, Ít hao nhựa và Chắc chắn.

![Giá đỡ dạng cây cạnh bảng chỉnh](docs/images/live-supports.png)

### Xem lớp 3D

Kéo thanh dưới để bản in mọc dần từ dưới lên hoặc rút ngược từ trên xuống. **▲ In lên** và **▼ Lùi xuống** tự chạy theo hai chiều. Thanh dọc nhảy theo từng lớp. Bạn có thể ẩn từng loại đường, xem số mét của mỗi loại, tô theo màu nhựa, chỉ hiện một lớp hoặc chuyển sang mặt cắt 2D.

![Mẫu gấu cắt ngang ở lớp 224](docs/images/layers.png)

### Mô phỏng bản in

Phát lại cả bản in theo màu nhựa thật, kèm lượng nhựa xả, số lần đổi khe và khối lượng dự kiến.

![Mô phỏng bản in theo màu nhựa](docs/images/simulation.png)

### Chỉnh dáng không cần khung xương

Kéo tay, đầu hoặc đuôi sang tư thế mới, bề mặt uốn theo. Bấm để ghim chỗ cần giữ yên, hoặc xoay một phần bằng vòng màu. Phần chân vẫn đứng yên trên bàn in.

![Nâng tay gấu lên](docs/images/pose.png)

### Tô màu

- Đọc màu có sẵn trong tệp OBJ và GLB, từ ảnh, vật liệu hoặc đỉnh, rồi gom về tối đa bốn khe nhựa.
- **Đổ màu** cả một vùng bằng một lần bấm. Màu dừng ở nếp gấp sắc và viền màu khác.
- Dùng **Cọ** để tô tay từng chi tiết.

![Công cụ đổ màu](docs/images/paint.png)

### Tách mẫu và tạo ngàm

Cắt mẫu tại chỗ thắt tự nhiên như cổ, tay, đuôi, theo các bộ phận của tượng người đứng, hoặc theo trục. Mỗi mối ghép dùng chốt, hốc nam châm hoặc cả hai. Ứng dụng tìm hướng đặt ít giá đỡ hơn, và báo khi mảnh không có mặt đặt vững hoặc mối ghép quá nhỏ cho nam châm.

![Đầu gấu tách ở cổ, có chốt định vị](docs/images/split.png)

### Nhiều tấm in, xếp theo màu

Chia vật thể ra nhiều tấm 256 × 256 mm. Nút **Xếp theo màu** đưa mỗi màu nhựa về một tấm và gom vật nhiều màu vào chung, nhờ đó giảm nhựa xả.

![Ba tấm sau khi xếp theo màu](docs/images/plates.png)

### Vá lưới và sửa hình khối

- **Vá lưới** bít lỗ, lật mặt ngược và bỏ mặt thừa, giữ nguyên hình và màu. Mẫu hỏng nặng có thể **Dựng lại khối**.
- **Đắp / Khoét** hộp, trụ, cầu, nón hoặc hình tự vẽ.
- Dời, xoay, đổi cỡ, đặt mặt xuống bàn, và hoàn tác mọi thao tác. Tệp gốc không bị sửa.

### Mọi thông số ở một chỗ

Tìm trong hơn 640 thông số của Bambu Studio bằng tên tiếng Việt hoặc tên khóa. Bộ lọc **Đang dùng** liệt kê 135 mục mà bộ cắt này có xử lý. Những mục còn lại chỉ được lưu trong dự án.

![Thông số nâng cao](docs/images/settings.png)

### Thư viện mẫu

32 mẫu của NASA, Prusa và RainnWorks, tải từ kho gốc khi bạn cần.

![Thư viện mẫu](docs/images/library.png)

### Điều khiển máy in qua Wi-Fi

Dò máy A1 trong mạng nội bộ, gửi bản in, xem camera, chỉnh nhiệt độ, tạm dừng hoặc dừng. Máy in cần bật **Chỉ LAN** và **Chế độ nhà phát triển**. Bambu không cho phần mềm ngoài in qua đám mây, nên với cách đó ứng dụng chuyển tấm in sang Bambu Studio. Phần này mới thử với máy in giả lập.

![Trang máy in](docs/images/printer.png)

## Định dạng tệp

| | Định dạng |
|---|---|
| Mở | STL, 3MF, OBJ, GLB |
| Lưu | 3MF |
| Xuất | G-code cho A1, đầu phun 0,4 mm, nhựa PLA |

Chưa đọc được GLB nén Draco hoặc Meshopt và ảnh WebP.

## Phím tắt

| Phím | Tác dụng | Phím | Tác dụng |
|---|---|---|---|
| V | Chọn / Dời | D | Chỉnh dáng |
| R | Xoay | Ctrl + Enter | Cắt lớp, sau đó là In |
| S | Đổi cỡ | Ctrl + Z / Y | Hoàn tác / Làm lại |
| F | Đặt mặt | ↑ ↓ | Đổi lớp |
| E | Đắp / Khoét | ← → | Đi từng đoạn trong lớp |
| P | Tô màu | Phím cách | Chạy / dừng bản in |

## Biên dịch từ mã nguồn

Dự án phát triển trên Linux x86-64 (gói của Ubuntu 24.04), X11, Rust 1.101 và Node.js 26. Chưa có bản dựng sẵn để tải.

**1. Gói hệ thống**

```bash
sudo apt install build-essential git cmake python3 clang-18 llvm-18 libgtk-3-dev libwebkit2gtk-4.1-dev wmctrl zenity
```

Cài Rust bằng [rustup](https://rustup.rs) và bản [Node.js](https://nodejs.org) mới.

**2. Trình biên dịch Blood**

Các thuật toán lõi viết bằng [Blood](https://github.com/jkindrix/blood), một ngôn ngữ nghiên cứu. Kho của Blood có sẵn trình biên dịch.

```bash
mkdir -p ~/.local/opt/vig-blood && cd ~/.local/opt/vig-blood
git clone https://github.com/jkindrix/blood.git source
git -C source checkout 3ceccbd2d0a57d43bf6d45a197fdc90d553eddf2
cat > env <<'EOF'
vigroot="$HOME/.local/opt/vig-blood"
export PATH="/usr/lib/llvm-18/bin:$PATH"
export BLOOD_RUNTIME="$vigroot/source/bootstrap/libblood_runtime_blood.a"
export RUNTIME_A="$BLOOD_RUNTIME" BLOOD_RUST_RUNTIME="$BLOOD_RUNTIME" BLOOD_STDLIB="$vigroot/source/stdlib"
EOF
```

**3. Ứng dụng**

```bash
git clone https://github.com/vigstudio/VigStudioLab3D.git
cd VigStudioLab3D/desktop
npm ci
npm run build
./build-local.sh --locked
./target/release/vigstudio-lab ../examples/bear.obj
```

## Kiểm thử

```bash
cargo test --release                                             # lõi cắt lớp
cd desktop
for t in printer plates workspace; do node $t.test.js; done      # giao diện
cargo test --release                                             # ứng dụng
```

## Cấu trúc mã nguồn

| Thư mục | Nội dung |
|---|---|
| `blood/` | Các phép tính hình học và cắt lớp viết bằng Blood |
| `src/` | Lõi cắt lớp bằng Rust: gọi các phép tính trên, ghi 3MF và G-code cho A1 |
| `desktop/src/` | Phần nền Tauri: đọc tệp, vá lưới, tách mẫu, chỉnh dáng, kết nối máy in |
| `desktop/*.js`, `desktop/ui/` | Giao diện viết bằng JavaScript và Three.js |
| `examples/` | Mẫu gấu và kịch bản tạo ra mẫu |
| `docs/` | [Hướng dẫn chi tiết](docs/HUONG-DAN.md) và ảnh chụp |

Phép offset đa giác dùng Clipper2, phép toán khối dùng Manifold.

## Giới hạn

- Chỉ xuất được cho Bambu Lab A1, đầu phun 0,4 mm, nhựa PLA.
- Bản in quá 16 triệu đoạn chỉ xem được dạng lớp phẳng.
- Chỉnh dáng không chặn các phần xuyên vào nhau. Chi tiết mảnh nằm sát nhau có thể kéo theo nhau.
- Cảnh báo về giá đỡ và độ vững dựa trên hình học, không tính độ bám, độ võng hay độ bền.

## Nguồn sử dụng

- `a1.json` chứa hồ sơ và G-code máy A1 của [Bambu Studio](https://github.com/bambulab/BambuStudio); `desktop/settings.json` được tạo từ định nghĩa thông số của phần mềm này. Bambu Studio dùng giấy phép AGPL-3.0.
- Mẫu trong thư viện thuộc về tác giả của chúng: [NASA](https://github.com/nasa/NASA-3D-Resources), Prusa (GPL v2) và RainnWorks (CC BY-NC-SA 4.0). Mỗi mẫu trong ứng dụng có liên kết tới nguồn. Ảnh thu nhỏ nằm ở `desktop/ui/models`.

## Giấy phép

[GNU Affero General Public License v3.0](LICENSE). Nếu bạn chia sẻ bản đã sửa, hoặc cho người khác dùng bản đó qua mạng, bạn phải cung cấp mã nguồn của nó theo cùng giấy phép.

Mẫu trong thư viện và ảnh thu nhỏ của chúng giữ giấy phép của tác giả, đã ghi ở trên.

Đây là dự án độc lập, không liên kết với Bambu Lab và không được Bambu Lab bảo trợ.
