# Changelog

Semua perubahan penting Getta didokumentasikan di sini dan di `CHANGELOG.md`.
Versi terbaru di atas.

## v1.4.0

Redesain antarmuka yang lengkap dengan gerakan yang lebih tenang dan rasa native.

## Fitur baru

- **Antarmuka field station.** Semua layar kini memakai satu sistem token fog, tinta dan mint pada tema terang dan gelap, dengan heading Fraunces dan struktur hairline.
- **Palet perintah di sidebar.** Pencarian dan tindakan terbuka dari tombol sidebar yang terlihat dan menampilkan pintasannya.

## Peningkatan

- **Gerakan berurutan yang lebih tenang.** Bagian naik bergantian pada setiap layar, ikon nav aktif muncul dengan pop saat pindah, dan garis bawah di Home menggambar dirinya sendiri.
- **Kedalaman ambient.** Cahaya aksen lembut duduk di belakang latar paper, kartu terangkat saat hover, dan bar jendela sempit menjadi kaca buram.
- **Warna aksen pilihan terbawa ke mana-mana.** Memilih warna aksen di Pengaturan kini mewarnai permukaan lembut, ring dan progres, bukan hanya tombol.
- **Sentuhan native.** Scrollbar lebih tipis, kontrol melewati jeda zoom ketuk ganda, dan umpan balik tekan konsisten di semua tombol.

## Perbaikan bug

- **Bar bawah mobile tetap tersembunyi.** Kini menampilkan keenam tujuan dalam bar enam kolom.
- **Dialog pemulihan tidak terformat.** Sebelumnya meminjam kelas yang terikat pada onboarding dan kini punya gayanya sendiri.
- **Ring fokus terlalu samar.** Field teks utama dan palet perintah kini menampilkan ring fokus yang solid.
- **Chip ekstensi Pustaka salah membaca folder bertitik.** Kini hanya ekstensi akhir dari nama file yang dibaca.

## v1.3.4

Pencocokan aturan yang benar dan penyiapan engine pertama kali yang lebih lancar.

## Peningkatan

- **Pencocokan aturan diuji.** Pencocokan pada batas host dan jendela jam hening kini punya unit test, termasuk jendela yang melewati tengah malam.

## Perbaikan bug

- **Aturan unduhan cocok ke host mirip.** Pola seperti `youtube` tidak lagi berlaku untuk `notyoutube.example` atau untuk parameter redirect. Pencocokan kini memakai batas label host, dan jalur aturan diperiksa hanya terhadap path URL.
- **Onboarding mewajibkan FFmpeg.** Kini hanya yt-dlp yang wajib, jadi pengguna Linux tanpa paket FFmpeg distro bisa menyelesaikan penyiapan. Kegagalan FFmpeg ditampilkan sebagai peringatan, bukan error.
- **Onboarding tidak memberi hasil pemasangan.** Kini dikonfirmasi versi yt-dlp terpasang atau dilaporkan bahwa engine masih belum ada.

## v1.3.3

Umpan balik pemasangan engine di semua platform, dependensi terkini, dan build Rust tanpa warning.

## Peningkatan

- **Dependensi terkini.** Svelte, SvelteKit, Tauri API dan CLI, plugin dialog, font, Vitest, sha2, zip, regex, dan which diperbarui, dan versi minor Tauri JavaScript serta Rust tetap selaras.
- **Build Rust lebih bersih.** Kode mati dihapus dan crate kini terkompilasi tanpa warning.

## Perbaikan bug

- **Pemasangan dan pembaruan engine tidak melakukan apa pun di Windows.** File sementara kehilangan ekstensi `.exe`, jadi biner yang diunduh tidak bisa diverifikasi dan update yt-dlp maupun pemasangan FFmpeg berakhir gagal. Nama sementara kini mempertahankan ekstensinya.
- **Tidak ada umpan balik setelah aksi engine.** Pengaturan kini melaporkan versi terpasang, memberi tahu bila engine sudah versi terbaru, dan memperingatkan bila masih tidak terdeteksi.
- **Bagian Engine bisa berputar selamanya.** Gagal memuat status kini menampilkan pesan error dengan tombol Coba lagi, bukan spinner permanen.

## v1.3.2

Perbaikan aksesibilitas untuk penahanan fokus dialog dan penanganan reduced-motion, plus sisa lokalisasi yang tertinggal.

## Perbaikan bug

- **Penahanan fokus dialog.** Dialog onboarding dan recovery kini menjaga siklus Tab tetap di dalamnya, sama seperti dialog palette dan library.
- **Konsistensi reduced-motion.** Preferensi reduced-motion OS kini juga menenangkan animasi CSS, dan setting dalam aplikasi kini juga menenangkan transisi toast.
- **Teks dan tanggal yang belum terlokalisasi.** Placeholder SHA-256 kini diterjemahkan, dan stempel waktu lama kini memformat tanggal dalam bahasa aplikasi.

## v1.3.1

Perbaikan aksesibilitas dan penyempurnaan untuk visibilitas fokus, label terlokalisasi, dan kontras tema terang.

## Peningkatan

- **Kebersihan dependensi.** Versi serde dan pin-project-lite yang terkunci berpindah dari rilis yanked, dan toast error kini memakai satu jalur format.

## Perbaikan bug

- **Fokus keyboard tak terlihat.** URL bar Home, form follow, dan pencarian command palette kini menampilkan ring fokus saat fieldnya menerima fokus keyboard.
- **Label Inggris hardcoded.** Label landmark, grup, dialog, dan tombol yang tetap berbahasa Inggris di UI Indonesia kini terlokalisasi.
- **Kontras tema terang.** Teks muted dan semantik di permukaan terang kini memenuhi ambang kontras 4.5:1.

## v1.3.0

Penyempurnaan toast: animasi keluar, status success dan warning yang lengkap, pengumuman screen reader, dan riwayat notifikasi yang bisa dibuka.

## Fitur baru

- **Riwayat notifikasi.** Settings menampilkan 20 notifikasi terakhir dari sesi ini beserta jenis dan waktu relatifnya, dan bisa menghapusnya.
- **Pengumuman screen reader.** Browser yang mendukung `ariaNotify` mengumumkan error dengan prioritas tinggi dan lainnya dengan prioritas normal, dengan live region sebagai fallback.

## Peningkatan

- **Gerak toast.** Toast kini memudar saat keluar dan tumpukan bergeser mulus ketika satu toast pergi, dan tingginya dibatasi sehingga pesan panjang bergulir di dalam toast.
- **Jenis toast lengkap.** Aksi selesai di seluruh aplikasi menampilkan centang success, temuan duplikat dan cookie kedaluwarsa menampilkan warning, dan baris riwayat mengumumkan jenisnya ke teknologi bantu.
- **Cakupan tes.** Tes interaksi komponen, tes riwayat toast, dan penjaga paritas locale plus key duplikat berjalan di CI.

## Perbaikan bug

- **Fokus setelah toast berfokus pergi.** Fokus kini berpindah ke toast berikutnya meskipun toast yang pergi masih dalam animasi keluar.

## v1.2.7

Perbaikan penyelarasan build rilis untuk versi paket JavaScript dan Rust Tauri.

## Perbaikan bug

- **Penyelarasan versi Tauri.** JavaScript API dipatok ke lini minor 2.12 yang cocok dengan crate Rust, sehingga build rilis kembali lolos pemeriksaan versi.
- **Penjaga penyelarasan.** Tes otomatis kini gagal jika versi minor Tauri JavaScript dan Rust yang terkunci saling menjauh.

## v1.2.6

Dependensi terkini dan penanganan berkas lokal yang lebih lancar untuk fitur yang sudah ada.

## Peningkatan

- **Dependensi terkini.** Svelte, SvelteKit, Tauri API, plugin Vite, Vitest, sha2, zip, dan entri lock transitif anyhow kini mutakhir.
- **Batas berkas async.** Riwayat, follow, ekspor, pemeriksaan kesehatan, cadangan, dan daftar profil tidak lagi memblokir worker async dengan IO berkas sinkron.
- **Cadangan antrean lengkap.** Checksum yang diharapkan, ID preset, mode unduhan langsung, dan template nama file kini bertahan saat ekspor dan impor antrean.

## Perbaikan bug

- **Segarkan antrean setelah cek follow.** Pemeriksaan follow dan pemulihan recovery kini menyegarkan antrean yang terlihat alih-alih bergantung pada pemuatan awal satu kali.

## v1.2.5

Penyempurnaan fitur yang sudah ada untuk unduhan native yang lebih lancar dan layar Pengaturan yang lebih bersih.

## Peningkatan

- **Unduhan langsung native.** Penulisan berkas kini memakai IO async dan hash checksum berjalan di luar worker async.
- **Grafik dependensi Rust lebih kecil.** Lima crate yang tidak terpakai dihapus tanpa mengubah perilaku.
- **Field pengaturan yang tidak terpakai.** Pengaturan `shortcuts` yang tidak aktif dan field domain bucket cookie yang tidak terpakai dihapus, sementara berkas pengaturan lama tetap bisa dimuat.
- **Profil aktif.** Pengaturan kini menandai profil yang sudah dimuat dan mematikan tombol memuatnya lagi.
- **Usia bucket cookie.** Tiap bucket kini menampilkan tanggal ditambahkan.
- **Penjaga lokal.** Tes otomatis kini memverifikasi paritas bahasa, nilai string, nilai kosong, dan paritas placeholder.

## Perbaikan bug

- **Error tautan dalam.** Promise tautan dalam dan pembersihan listener kini menangani penolakan alih-alih muncul sebagai error yang tidak tertangani.
- **Kegagalan checksum.** Kegagalan flush dan tugas hashing kini melaporkan penyebab aslinya, bukan terlihat seperti ketidakcocokan biasa.

## v1.2.4

Audit pengkabelan fitur: semua command, event, pengaturan, dan label yang dideklarasikan kini tersambung. Tidak ada fitur baru.

## Perbaikan bug

- **Dua label Pengaturan tidak punya kunci terjemahan.** Nama default folder pintar dan label kualitas preset kini tersedia di kedua bahasa.
- **Template nama file preset tersimpan tapi tidak dipakai.** Menerapkan preset kini menimpa template nama unduhan, dan timpaan itu bisa diubah di Opsi lanjutan serta ikut tersimpan saat ekspor/impor antrean.
- **Nama profil aktif tidak pernah dicatat.** Memuat profil kini menyimpan namanya, sehingga Pengaturan bisa menunjukkan profil yang sedang dipakai.

## Verifikasi

- Seluruh 48 command IPC yang didefinisikan di Rust terdaftar dan punya method frontend yang cocok.
- Semua event yang dikirim backend punya pendengar frontend, dan sebaliknya.
- Tidak ada kunci terjemahan yang dipakai kode tapi hilang di salah satu bahasa.
- Pemeriksaan lokal: nol error dan warning tipe, seluruh unit test lulus, build bersih, tanpa em atau en dash.

## v1.2.3

Audit mendalam ketiga: konkurensi, batas sumber daya, dan stabilitas sesi panjang. Tidak ada fitur baru.

## Perbaikan bug

- **Resume bisa menyebabkan deadlock antrean.** Pengaturan kini dibaca lebih dulu, baru kunci antrean.
- **Tulisan pengaturan memblokir pembaruan progres.** Otomasi dan mode aman kini mengkloning dan melepas kunci sebelum menyimpan ke disk.
- **API lokal memiliki koneksi tanpa batas.** Soket kini dibatasi dan tiap pembacaan punya timeout lima detik.
- **Pengiriman webhook bisa menumpuk.** Semaphore membatasi jumlah pengiriman dan membuang kelebihannya.
- **Reset mode aman bisa beda dengan isi disk.** Berkas disimpan dulu, memori diperbarui hanya jika berhasil.
- **Ganti nama massal bisa memisahkan path dari file.** State ditulis dulu, file dipindah kemudian, dan kegagalan memindah mengembalikan state.
- **Pulihkan cadangan bisa meninggalkan state setengah.** Semua anggota ZIP divalidasi sebelum ada file yang diganti, dan cadangan ditulis ke file sementara dulu.
- **Unduhan langsung yang dibatalkan meninggalkan file `.part`.** Jalur partial kini disimpan di item dan dihapus saat batal atau hapus.
- **ffprobe yang menggantung memblokir worker selamanya.** Probe kini berjalan di pool blocking dengan timeout 20 detik.
- **Badai retry bisa melewati batas.** Penghitungan dan pengambilan slot retry kini terjadi dalam satu kunci.
- **Log audit tumbuh tanpa batas.** Log kini diputar ke `.old.jsonl` setelah 2 MB.
- **File watch folder yang tidak bisa dibaca diproses terus.** File kini dipindahkan ke samping, yang juga mencegah kegagalan berulang memicu mode aman.
- **Gagal mendaftarkan listener membuat store mandek selamanya.** Kini percobaan ulang diizinkan.
- **Snapshot basi bisa menimpa selesai yang lebih baru.** Refresh mengabaikan snapshot yang diminta sebelum event antrean terakhir.
- **Gagal mengambil riwayat mematikan percobaan ulang.** Flag hanya ditetapkan setelah sukses, dan pembersihan riwayat memaksa muat ulang.
- **CLI pause/resume tidak menyegarkan antrean dan bisa melempar error.** Kini menyegarkan dengan benar dan melaporkan kegagalan.
- **Beberapa rantai IPC saat start tanpa penanggal error.** Kini menangkap error dan tetap berjalan.
- **Mengedit metadata pustaka memindahkan fokus keyboard.** Entri aktif kini diperbarui di tempat.
- **Error IPC pada gagang geser dan batal jadwal tidak terlihat.** Kini lewat penangan error bersama.
- **Reset mode aman dari Pengaturan tanpa pesan error.** Kegagalan kini menampilkan toast.

## v1.2.2

Audit mendalam kedua: kepemilikan modal, state yang tahan mati listrik, startup lebih cepat, dan runtime lebih ringan. Tidak ada fitur baru.

## Perbaikan bug

- **Escape menutup dua dialog sekaligus.** Saat pertama kali buka, Ctrl+K lalu Escape juga melewati onboarding atau membuang item pemulihan. Stack modal terpusat kini meneruskan pintasan hanya ke dialog teratas.
- **Palette perintah tidak menjebak fokus.** Tab bisa mencapai halaman di belakang dan Enter bisa memicu aksi palette serta tombol latar. Fokus kini dibatasi dan dikembalikan saat ditutup.
- **Escape saat instalasi engine melewati onboarding.** Kini diabaikan saat instalasi berjalan.
- **Perubahan interval follow gagal tanpa pesan.** Kini menampilkan error dan mengembalikan pilihan; klik cepat diabaikan saat permintaan berjalan.
- **Instalasi update melakukan pengecekan ulang.** Objek update yang sudah didapat dipakai ulang, menghindari permintaan jaringan kedua.
- **Tombol health dan berkas diagnostik bisa diklik berulang.** Masing-masing punya penjaga saat proses berjalan.
- **Pembatalan pemulihan menyembunyikan error backend.** Gagal membatalkan menjaga dialog tetap terbuka dan menampilkan error.
- **Tulisan state tidak disiram sebelum diganti nama.** Pengaturan, riwayat, dan pemulihan kini memanggil `sync_all()` sebelum rename serta menyiram direktori induk, sehingga mati listrik tidak meninggalkan berkas kosong.
- **Berkas state rusak kehilangan data yang berhasil diselamatkan.** Nilai hasil pemulihan kini ditulis kembali ke jalur aslinya.
- **Impor antrean 500 link menulis ulang recovery 500 kali.** Impor kini mengumpulkan dulu, menulis recovery sekali, emit sekali, dan menjadwalkan sekali, serta melaporkan link yang dilewati.
- **Diagnostik memblokir worker async.** Kini dijalankan di `spawn_blocking`.
- **Ekspor antrean kehilangan jadwal dan prioritas.** Semua field enqueue kini dipertahankan.
- **Berkas pengaturan lama mendapat default salah.** Default tiap field kini memakai nilai yang dimaksud, sehingga webhook, pemendek tautan, dan jam hening tetap benar setelah upgrade.
- **Aturan unduhan mencocokkan seluruh URL.** Kini mencocokkan host hasil parsing, sehingga parameter redirect tidak bisa menerapkan aturan ke situs lain.
- **Instalasi FFmpeg tidak diverifikasi.** Arsip terlalu kecil ditolak dan tiap biner hasil ekstraksi harus menjalankan `-version` sebelum diterima; kegagalan ffprobe tidak menggagalkan ffmpeg yang sudah bekerja.
- **Nama file sementara instalasi yt-dlp bisa bentrok.** Kini memakai suffix nanodetik dan penghitung.
- **Tidak adanya FFmpeg memicu peringatan engine rusak.** Peringatan kini hanya bergantung pada yt-dlp; FFmpeg dilaporkan terpisah.
- **Cookie kedaluwarsa dilaporkan sehat.** Berkas cookie yang semua sesinya kedaluwarsa kini ditandai tidak sehat.
- **Token API lokal berubah tiap restart.** Token yang dibuat kini disimpan di pengaturan.
- **Perintah CLI pause dan resume bisa hilang sebelum UI siap.** Kini dibuffer bersama tautan dalam.
- **URL torrent dengan query diklasifikasikan tidak konsisten.** Deteksi kini memakai jalur hasil parsing.

## v1.2.1

Audit native mendalam dan putaran optimalisasi. Tidak ada fitur baru.

## Perbaikan bug

- **Tab Riwayat selalu kosong saat pertama dibuka.** Field history di store unduhan tidak reaktif, sehingga daftar turunan menyimpan nilai awal.
- **Mengurutkan saat filter grup memindahkan item yang salah.** Urutan kini dimatikan saat filter grup aktif karena indeks tampilan tidak sama dengan indeks antrean.
- **Enqueue clipboard gagal menampilkan dua toast.** Error IPC asli dan pesan link tidak valid muncul bersamaan.
- **Keluar dari Beranda saat analisis menyisakan IPC.** Timer debounce kini dibersihkan saat komponen dihancurkan.
- **Ganti preset menyisakan prioritas atau kecepatan lama.** Nilai nol kini diterapkan, bukan dianggap belum diatur.
- **Refresh setelah aksi tidak berpengaruh.** Edit massal, impor, serta CLI pause/resume kini benar-benar mengambil snapshot baru.
- **Grafik kecepatan dibangun ulang tiap sampel.** Hanya id yang berubah yang ditambahkan dan dipangkas memakai set, menghilangkan pembersihan O(n²) per tick.
- **Baris antrean tidak lagi melakukan pencarian indeks O(n²).** Loop each langsung memberikan indeks drag.
- **Dialog media tidak mengelola fokus.** Saat dibuka fokus masuk ke dalam, Tab dibatasi, dan fokus dikembalikan saat ditutup.
- **Baris audit yang identik merusak daftar.** Daftar kini memakai kunci indeks.
- **Toast yang ditutup masih punya timer aktif.** Id timeout disimpan dan dibatalkan saat ditutup manual.
- **Aksi antrean yang gagal tidak terlihat.** Pause, batal, retry, dan pindah kini melaporkan error lewat toast.
- **Penjaga disk hanya bekerja di Windows.** macOS dan Linux kini memakai `statvfs`, dan penjadwal memakai hasil cache lima detik alih-alih membaca riwayat dan log tiap awal unduhan.
- **Verifikasi checksum memuat seluruh file ke memori.** Unduhan besar kini dihash per 1 MiB, dan ketidakcocokan hanya mencatat satu kegagalan tanpa retry palsu.
- **Unduhan langsung mengabaikan proxy.** Proxy yang dikonfigurasi kini diterapkan ke downloader native.
- **Unduhan langsung mengabaikan checksum.** File `.part` dihash sebelum diganti nama bila SHA-256 diharapkan ada.
- **Pemulihan cadangan bentrok dengan unduhan dan pengaturan basi.** Pemulihan kini mengambil lock riwayat dan memuat ulang pengaturan ke memori.
- **Kanal follow ditandai sudah dilihat saat linknya sudah antre.** Hanya enqueue baru yang benar-benar masuk yang maju, dan kanal yang dihapus saat fetch tidak dihidupkan lagi.
- **File watch folder berisi duplikat diproses terus.** File yang diproses selalu diganti ke samping.
- **Monitor clipboard bereaksi pada teks sembarangan.** Kini hanya menerima konten yang menyerupai link.
- **Client webhook tanpa timeout.** Client bersama sepuluh detik mencegah socket bocor.
- **API lokal bisa memotong body besar.** Permintaan kini membaca `Content-Length` dengan batas keras.
- **Pengambilan riwayat mengulang izin aset berkali-kali.** Path yang diizinkan kini di-cache di state aplikasi.

## v1.2.0

Alat daya: impor massal, edit antrean banyak, dan toggle mode fokus.

## Fitur baru

- **Impor link massal.** Baca file `.txt`, `.json`, atau `.html` dari Beranda, ambil link unik, dan antrekan hingga 500 sekaligus.
- **Edit antrean massal.** Pilih beberapa baris antrean dan terapkan prioritas serta nama grup ke semuanya sekaligus.
- **Mode fokus.** Sembunyikan sidebar dengan satu klik dari bagian bawah sidebar untuk area kerja yang lebih luas.

## v1.1.0

Wave keandalan: mode aman, undo, proteksi badai retry, penjaga disk, dan berkas diagnostik.

## Fitur baru

- **Mode aman.** Setelah lima kegagalan otomasi, Getta mematikan RSS, watch folder, dan monitor clipboard sampai Anda meresetnya. Penghitung menunjukkan berapa kegagalan yang memicunya.
- **Undo penghapusan.** Menghapus entri dari Pustaka kini bisa dibatalkan dari banner sebelum banner hilang.
- **Proteksi badai retry.** Batas yang bisa diatur membatasi jumlah item yang menunggu retry secara bersamaan.
- **Penjaga disk.** Atur ruang disk minimum dalam GB. Unduhan baru berhenti saat ambang terlampaui; nol mematikannya.
- **Skor kesehatan unduhan.** Item dengan transfer mandek atau error berulang menampilkan skor kesehatan di antrean.
- **Berkas diagnostik.** Buat satu ZIP berisi data kesehatan, log audit, dan versi aplikasi tanpa token atau cookie untuk laporan bug.

## v1.0.0

Titik stabil: API lokal, perintah CLI, dan integrasi akhir.

## Fitur baru

- **API lokal.** Server opsional hanya loopback pada port 17842 dengan token yang dihasilkan otomatis. Menerima `POST /add` dengan `{"url":"..."}` dan `GET /status`, serta tidak pernah membuka antarmuka publik.
- **Perintah CLI.** `getta <url>` atau `getta add <url>` mengantrekan link ke aplikasi yang berjalan. `getta pause` dan `getta resume` mengendalikan semua unduhan.
- **Jembatan pintasan keyboard.** Perintah CLI pause dan resume dikirim ke antarmuka lewat event, sehingga jendela yang berjalan tetap menjadi sumber kebenaran.

## v0.20.0

Otomasi lanjutan: feed RSS, interval follow per kanal, monitor clipboard, profil pengaturan, dan filter antrean yang lebih pintar.

## Fitur baru

- **Feed RSS.** Tambahkan URL feed di Pengaturan. Entri baru diurai dan diantrekan otomatis, dengan daftar sudah dilihat dan catatan audit lokal.
- **Interval follow per kanal.** Pilih 15 menit, 1 jam, 6 jam, atau 1 hari untuk tiap kanal yang diikuti, bukan satu interval enam jam global.
- **Monitor clipboard.** Saat aktif, Getta memantau clipboard dan mengantrekan link begitu link baru muncul.
- **Profil pengaturan.** Simpan pengaturan saat ini sebagai profil bernama dan kembalikan ke profil itu kapan saja.
- **Filter grup dan statistik antrean.** Filter antrean berdasarkan grup dan lihat jumlah aktif, menunggu, selesai, gagal, serta total byte di atas daftar.

## v0.19.0

Update besar: unduhan langsung native, otomasi antrean, metadata pustaka yang kaya, dan alat data lokal.

## Fitur baru

- **Unduhan langsung native.** Link file http(s) kini mengalir lewat Getta sendiri, dengan resume `.part`, batas kecepatan per item, dan progres nyata. yt-dlp tidak diperlukan untuk file biasa.
- **Prioritas dan jam hening.** Beri item prioritas Rendah sampai Segera. Penjadwal memulai prioritas lebih tinggi dulu dan bisa menahan unduhan baru pada jam hening yang diatur.
- **Preset unduhan.** Simpan kualitas, mode, folder, template, prioritas, dan kecepatan sebagai preset, lalu pakai dari Beranda dalam satu klik.
- **Kebijakan retry yang bisa diatur.** Atur jeda awal dan pengali, bukan backoff eksponensial tetap.
- **Verifikasi checksum.** Masukkan SHA-256 yang diharapkan dan Getta memeriksa file selesai sebelum menandainya berhasil.
- **Notifikasi webhook.** Kirim peristiwa JSON ke endpoint lokal atau self-hosted saat unduhan selesai atau gagal.
- **Aksi setelah unduhan.** Otomatis memindahkan atau menyalin file selesai ke folder kedua.
- **Metadata pustaka.** Tambahkan tag, peringkat 1 sampai 5, catatan, favorit, dan penanda tonton nanti pada item selesai.
- **Ganti nama massal.** Ubah nama file terpilih dengan template yang memakai judul, situs, id, dan nama lama, aman dari benturan.
- **Analitik penyimpanan.** Lihat total byte terunduh dan rincian per situs di Pustaka.
- **Folder pintar.** Simpan pencarian pustaka sebagai definisi folder bernama di Pengaturan.
- **Cadangkan dan pulihkan.** Buat satu ZIP berisi pengaturan, riwayat, follow, dan pemulihan, lalu pulihkan kemudian.
- **Log audit.** Catatan lokal appended untuk enqueue, ganti nama, cadangan, dan aktivitas watch folder.
- **Pemeriksaan kesehatan.** Cek ruang disk dan apakah folder keluaran bisa ditulis dari Tentang.
- **Ekspor pustaka offline.** Ekspor entri selesai ke galeri HTML mandiri.
- **Warna aksen dan mode ringkas.** Pilih aksen kustom dan aktifkan tata letak lebih padat.
- **Watch folder.** Letakkan file `.txt` berisi link ke sebuah folder dan Getta mengantrekannya otomatis.
- **Pemendek tautan.** Shortener yang dikenal dibuka dulu sebelum analisis dan enqueue.
- **Aturan bersyarat.** Aturan unduhan kini juga bisa menetapkan prioritas atau memakai preset.

## v0.18.0

Unduhan terjadwal, impor link dari file, dan audit native putaran ketiga.

## Fitur baru

- **Unduhan terjadwal.** Atur waktu mulai di Beranda. Item menunggu di antrean dengan cap waktu yang terlihat dan bisa dimulai lebih awal dari barisnya. Jadwal tetap tersimpan saat aplikasi dibuka ulang lewat pemulihan.
- **Impor link dari file.** Beranda kini membaca file teks UTF-8 berisi link, menghapus duplikat, dan mengantrekan hingga 500 link sekaligus.

## Perbaikan bug

- **Link yang diteruskan tidak hilang lagi.** Link yang tiba sebelum antarmuka siap disimpan sementara lalu diputar ulang.
- **Semua link dari instance kedua diteruskan.** Sebelumnya hanya argumen URL pertama yang bertahan.
- **Reset menyelaraskan autostart sistem.** Entri peluncuran sistem kini mengikuti pengaturan yang tersimpan, tidak tetap aktif setelah reset.
- **Pemeriksaan follow yang berjalan tidak membatalkan perubahan baru.** Mengubah unduhan otomatis saat pemeriksaan tetap mempertahankan nilai baru.
- **Follow ganda terdeteksi lintas bentuk URL.** Perbedaan skema dan `www` tidak lagi membuat dua pemeriksaan untuk satu kanal.
- **Klik tray memulihkan jendela yang diminimalkan**, bukan menyembunyikannya.
- **Label tray mengikuti bahasa.** Mengubah bahasa kini menyusun ulang menu saat berjalan.
- **Jumlah impor dan pemulihan akurat.** Link yang digabung tidak lagi dihitung sebagai item baru.
- **Satu record rusak tidak menghapus seluruh file state.** Record riwayat, follow, dan pengaturan yang valid diselamatkan, berkas asli disimpan sebagai `.bad`.
- **Ekspor CSV bersifat atomik.** Kegagalan saat ekspor tidak meninggalkan file setengah jadi.
- **Edit aturan cepat diurutkan.** Mengubah dua aturan dengan cepat tidak lagi menggugurkan edit pertama.
- **Status bucket cookie jujur.** Toast sukses hanya muncul saat pengaturan benar-benar tersimpan.
- **Hotkey memilah link clipboard.** Menekan Ctrl+Shift+D dua kali tidak mengantrekan URL yang sama dua kali.
- **Semua link yang dijatuhkan masuk antrean.** Daftar URI dengan beberapa link tidak lagi kehilangan sisanya.
- **Label alat diterjemahkan saat berjalan.** Remux, encode ulang, dan original kini mengikuti bahasa yang dipilih.
- **Sakelar autostart mengikuti keadaan tersimpan.** Gagal menyimpan tidak lagi menampilkan sakelar sebagai aktif.
- **Error diagnostik terlihat.** Kegagalan muat ulang menghapus data basi, bukan membiarkan panel lama.
- **Label Inggris yang tersisa diterjemahkan.** Tagline, mesin siap, versi, identifier, dan lisensi memakai kunci lokal.
- **Menambah bucket tidak menghidupkan kembali bucket yang dihapus.** Edit bucket cepat diurutkan.

## v0.17.0

Profil per tautan, salin link antrean, dan audit native putaran berikutnya.

## Fitur baru

- **Profil situs.** Aturan unduhan kini bisa menimpa kualitas dan mode untuk link yang cocok, tidak hanya folder.
- **Salin URL sumber.** Setiap baris antrean punya tombol salin, jadi link bisa dipakai ulang tanpa membuka pustaka.

## Perbaikan bug

- **Jeda semua benar-benar menjeda.** Menjeda beberapa item tidak lagi membebaskan slot dan memulai unduhan yang menunggu.
- **Link tontonan tidak menarik seluruh playlist.** URL tontonan dengan `&list=` dianggap satu video kecuali entri playlist dipilih.
- **Unduhan ganda digabung.** Klik dua kali Download memakai item yang sudah aktif atau menunggu, bukan menulis file yang sama dua kali.
- **Unduhan subtitle masuk riwayat.** Pekerjaan subtitle saja kini mencatat entri selesai meski tidak menghasilkan file media.
- **Transfer tanpa ukuran tetap menampilkan byte.** Baris progres tanpa total kini memperbarui jumlah byte; file selesai melaporkan ukuran aslinya.
- **Error diklasifikasikan benar.** URL atau peringatan yang mengandung "404" atau "login" tidak lagi mengubah keputusan retry.
- **Error pratinjau menunjuk penyebabnya.** Baris `ERROR:` pertama mengalahkan peringatan di belakangnya.
- **Statistik saat buka tidak membengkak.** Item selesai yang sudah ada tidak dihitung sebagai selesai baru saat aplikasi dibuka.
- **Daftar bab mengikuti videonya.** Probes lambat tidak lagi memasang bab file lain ke video yang sedang diputar.
- **Batal memilih folder tidak bising.** Membatalkan dialog folder tidak lagi dilaporkan sebagai link tidak valid.
- **Teks status mengikuti bahasa.** Waktu di riwayat dan label status di Beranda mengikuti bahasa yang dipilih.
- **Lencana duplikat hanya untuk salinan ekstra.** File yang akan disimpan tidak diberi lencana duplikat.
- **Pencarian aman terhadap hasil basi.** Mengetik setelah analisis dimulai tidak membuat hasil lama mengulang pilihanmu.
- **Link tanpa skema menerima lebih banyak domain.** Deteksi host kini memakai TLD wajar apa pun, bukan daftar tetap.

## v0.16.0

Audit native putaran berikutnya, ambil link dengan seret, dan penulisan state yang lebih aman.

## Fitur baru

- **Jatuhkan link ke mana saja.** Seret URL dari browser ke Getta dan link langsung diambil tanpa dialog tambahan.

## Peningkatan

- **Toast lebih mudah diakses.** Region live selalu hadir, error memakai `alert`, dan tombol tutup diterjemahkan.
- **Dialog menerima fokus.** Onboarding dan dialog pemulihan memberi fokus diri dan tertutup dengan Escape.
- **Tanggal kedaluwarsa lokal.** Tanggal cookie memakai lokal perangkat, bukan UTC.

## Perbaikan bug

- **Pemulihan tetap tercatat.** Restore tidak menghapus entri recovery baru yang dibuat unduhan hasil restore.
- **Penulisan state diserial.** Unduhan bersamaan, ikutan, dan recovery tidak saling menimpa.
- **Gagal masuk ikutan tetap belum terlihat.** Link yang ditolak dicoba lagi pada pemeriksaan berikutnya.
- **Ikutan melihat lebih banyak unggahan.** Pemindaian playlist kini mencakup 200 entri per pemeriksaan.
- **Ekspor antrean mempertahankan opsi.** Format id, item playlist, dan folder tujuan ikut tersimpan.
- **Windows menyorot file.** Explorer menerima `/select,<path>` sebagai satu argumen.
- **Ekspor CSV tahan formula.** Sel yang diawali karakter formula dinetralisir.
- **Parameter alat berupa string.** Input angka tidak gagal saat menjalankan alat.
- **Alat menunggu FFmpeg.** Pemeriksaan mesin yang gagal menampilkan peringatan dan menonaktifkan Run.
- **Klik pengaturan tidak saling mengganggu.** Klik cepat pada aturan dan toggle tidak memakai state basi.
- **Onboarding melihat folder tersimpan.** Langkah 3 membaca output directory yang sudah ada.
- **Gagal mesin dan diagnostik terlihat.** Keduanya menampilkan tombol coba lagi.

## v0.15.0

Hasil audit mendalam dan dua kontrol unduhan baru.

## Fitur baru

- **Dependensi diperbarui.** Dua belas paket dan GitHub Actions naik ke versi baru.
- **Arsip unduhan.** Arsip ID opsional melewati link yang sudah diunduh, termasuk dalam playlist.
- **Coba ulang semua yang gagal.** Satu tombol memasukkan ulang semua item gagal dengan backoff dan pengaturan baru.

## Peningkatan

- **Waktu relatif lokal.** Waktu di pustaka dan ikutan mengikuti bahasa UI yang dipilih.
- **Statistik Beranda diperbarui.** Jumlah file dan byte tersimpan berubah saat Beranda tetap terbuka.
- **Pilihan palette direset.** Mengetik query baru menghapus seleksi keyboard yang lama.

## Perbaikan bug

- **PID basi dibersihkan.** Item selesai tidak menyimpan PID yang bisa membunuh proses lain saat dihapus.
- **Race saat lanjut diatasi.** Token generasi menghentikan job lama menimpa job pengganti.
- **Backoff retry dipertahankan.** Aktivitas antrean lain tidak bisa melewati tunggu setelah gagal rate-limit.
- **Playlist mencatat semua file.** Semua tujuan disimpan dan dihapus, bukan hanya file terakhir.
- **Cookie dan proxy berlaku di pratinjau.** Analisis dan pemeriksaan ikutan memakai konteks login yang sama dengan unduhan.
- **Instalasi mesin bersifat atomik.** Crash saat instalasi tidak meninggalkan yt-dlp yang terpotong.
- **Urutan antrean tetap benar.** Seret urutan menulis ke urutan yang ditampilkan UI.
- **Error Beranda terlihat.** Kegagalan memulai tidak menutup panel error.
- **Analisis lama diabaikan.** Pratinjau lambat tidak menimpa link yang lebih baru.
- **Pustaka tertutup dengan Escape.** Dialog mendengarkan window, bukan bergantung pada fokus.
- **Waktu relatif diterjemahkan.** String Inggris tidak muncul lagi di Bahasa Indonesia.

## v0.14.1

Progress, ETA, dan ukuran file muncul lagi saat mengunduh.

## Peningkatan

- **Catatan rilis sesuai standar.** Bagian Instalasi / Update kini ada dalam dua bahasa.
- **Nama installer diperbaiki.** Contoh di README cocok dengan nama aset rilis.

## Perbaikan bug

- **Progress dipaksa hidup.** yt-dlp diluncurkan dengan `--print`, yang diam-diam mematikan progress bar-nya. Getta kini mengirim `--progress`, sehingga persen, kecepatan, ETA, dan ukuran sampai ke UI secara real time.
- **Deteksi file dibuat eksplisit.** Path akhir kini berasal dari penanda `--print` berprefiks, sehingga file playlist dan hasil gabungan tercatat dengan benar.
- **Byte ditampilkan tanpa total.** Baris aktif menampilkan byte yang sudah terunduh meski situs tidak melaporkan ukuran total.

## v0.14.0

Konfigurasimu bisa dilihat dan dipindahkan.

## Fitur baru

- **Diagnostik di About.** Folder data, folder output, jumlah pustaka, channel diikuti, pemulihan tertunda, verifikasi mesin sekali klik, dan "Buka folder data".
- **Ekspor/impor antrean.** Simpan manifest ke file JSON dan muat ulang di komputer lain. Impor menerima maksimal 500 link per file.

## Perbaikan bug

- **Folder output kustom sekarang bisa diputar di pustaka.** File di luar Downloads dulu diblokir scope asset protocol. File yang dikenal kini ditambahkan ke scope saat unduhan selesai dan saat pustaka dimuat.
- **Pembersihan duplikat hanya menghapus file yang dikenal.** Perintah hapus kini memeriksa ulang path terhadap riwayat pustaka.

## v0.13.0

Atur urutan manifest sekarang.

## Fitur baru

- **Seret untuk menyusun antrean.** Item menunggu punya grip handle; seret untuk memindah posisinya. Bisa juga lewat keyboard: Tab ke grip, lalu tombol arah untuk memindah. Penyusunan ulang hanya berlaku untuk item menunggu.
- **Unduh lagi.** Pemutar pustaka kini menampilkan ukuran file dan tanggal, plus tombol "Unduh lagi" yang memasukkan item ke antrean dengan mode dan kualitas semula.
- **Item gagal ditandai merah.** Lencana antrean jadi merah saat ada item gagal.
- **Notifikasi lebih tenang.** Notifikasi selesai hanya terkirim saat jendela tidak fokus; toast di dalam aplikasi sudah konfirmasi.

## v0.12.0

Bekerja lebih cerdas: cari di antrean, pilih banyak item, urutkan pustaka.

## Fitur baru

- **Cari di antrean.** Filter sedang berjalan, menunggu, selesai, dan gagal berdasarkan judul, link, atau situs.
- **Urutkan pustaka.** Terbaru, terlama, nama, atau ukuran.
- **Pilih banyak.** Pilih entri di pustaka dan hapus sekaligus.
- **Hapus file duplikat.** Setelah memindai duplikat, hapus salinan berlebih dari disk (salinan pertama disimpan).
- **Periksa semua ikutan sekaligus** dari halaman Ikutan.

## Performa

- **Pekerjaan berat dipindah dari async runtime.** Pindai duplikat, cek integritas cookie, dan ffprobe chapters kini berjalan di blocking worker, jadi UI tetap gesit saat proses panjang.
- **Pengecekan ikutan diserialisasi.** Klik "periksa sekarang" berulang kali atau poll latar tidak bisa menambahkan unggahan yang sama dua kali.

## v0.11.2

Ctrl+Shift+D membaca clipboard secara native sekarang.

## Perbaikan bug

- **Ctrl+Shift+D mengantrekan dari clipboard.** Clipboard kini dibaca oleh backend Rust, bukan plugin frontend, jadi hotkey, tray, dan command palette membaca teks yang sama dengan error yang jelas kalau OS menolak.

## v0.11.1

Ctrl+Shift+D berfungsi lagi; toggle kurangi animasi benar-benar berfungsi.

## Perbaikan bug

- **Ctrl+Shift+D kembali mengantrekan dari clipboard.** Deteksi link kini menemukan URL di mana pun di clipboard: link Markdown, tanda kutip, tanda baca di akhir, karakter tak terlihat, dan host tanpa skema seperti `youtube.com/...` atau `youtu.be/...`. Clipboard yang tidak bisa dibaca dan "tidak ada link ditemukan" kini menghasilkan error yang berbeda.
- **Kurangi animasi sekarang bekerja.** Pengaturan mengatur atribut yang tidak dibaca CSS; animasi kini dimatikan saat aktif.

## v0.11.0

## Perbaikan bug

- **Crash tidak lagi membekukan antrean.** Mutex yang teracuni kini dipulihkan, bukan memicu panic di semua operasi berikutnya, jadi satu momen buruk tidak bisa menyetop semua unduhan.
- **Penulisan pengaturan yang berbarengan tidak lagi bertabrakan** pada file temp yang sama; setiap penulisan atomik memakai nama temp yang unik.
- **Parsing progress yt-dlp memakai ulang regex yang sudah terkompilasi**, tidak mengompilasi ulang per baris, menghemat CPU saat unduhan.

## Fitur baru

- **Menu tray "Unduh dari clipboard".** Tray mengantrekan link dari clipboard, menangani sama seperti hotkey global, lalu memunculkan jendela Getta.

## v0.10.2

## v0.10.2

Auto-update sekarang berfungsi benar di macOS.

## Perbaikan bug

- **Artifact updater macOS kini berbeda per arsitektur.** Build Apple Silicon dan Intel dikirim sebagai file terpisah, dan manifest updater menunjuk yang tepat untuk setiap Mac.

## v0.10.1

Perbaikan pipeline rilis; tidak ada perubahan aplikasi.

## Perbaikan bug

- **Pipeline penandatanganan diperbaiki.** Installer bertanda tangan dan manifest updater (`latest.json`) kini diproduksi dan dipublikasikan dalam satu tahap bersama rilisnya.

## v0.10.0

Getta sekarang bisa memperbarui dirinya sendiri.

## Fitur baru

- **Auto-update.** Halaman About menampilkan "Periksa pembaruan"; Getta mengunduh dan memasang rilis yang ditandatangani lalu restart. Di Linux berfungsi untuk AppImage.
- **Bucket cookie.** Simpan dan pakai ulang file cookies.txt per situs; ganti nama, periksa integritasnya secara lokal, atau pindahkan ke sampah dengan opsi pulihkan dan hapus permanen.
- **Chapter markers** di pemutar pustaka: lompat ke bab yang dibaca ffprobe.
- **Pindai duplikat** di pustaka: hash konten SHA-256, mengelompokkan duplikat, dan menghapus semua kecuali salinan pertama.
- **Pemeriksaan mesin** saat aplikasi dibuka: Getta memverifikasi yt-dlp dan FFmpeg bisa dijalankan dan memperingatkan kalau tidak.

## Peningkatan

- Dependensi diperbarui: keepawake 0.6.1, sanitize-filename 0.6.0, dirs 7.

## v0.9.0

Ikuti channel, aturan unduhan, fuzzy di mana-mana.

## Fitur baru

- **Ikuti channel.** Ikuti channel YouTube publik mana pun; Getta mendeteksi unggahan baru dan mengantrekannya. Opsional: cek latar tiap 6 jam dengan auto-unduh. Backlog yang sudah ada dilewati saat follow, jadi antrean tidak banjir.
- **Aturan unduhan.** Rute link ke folder berdasarkan pola, misalnya "youtube.com -> D:\Media\YouTube". Yang pertama cocok menang; folder yang dipilih manual selalu menang.
- **Command palette fuzzy.** Pencocokan subsequence dengan bonus batas kata, bukan sekadar substring.
- **Ekspor riwayat ke JSON** di samping opsi CSV.
- **Contact sheet**: sebarkan 20 frame sepanjang file ke dalam satu gambar.

## v0.8.0

Dua puluh dua alat di meja kerja, unduh subtitle saja, kecepatan pemutar.

## Fitur baru

- **Mode subtitle saja.** Unduh hanya aliran subtitle (SRT/VTT) tanpa media, dari pemilih mode di Beranda.
- **Enam alat baru:** gambar waveform, perkuat volume, potong sunyi, potong jadi kotak, gabung video + audio (ganti audio), sisipkan cover ke MP3.
- **Kecepatan putar** di pemutar inline: 0.5x sampai 3x.
- **Ekspor riwayat ke CSV** dari tab Riwayat.

## v0.7.0

Meja kerja bertumbuh dari 4 menjadi 16 alat, dikelompokkan per tipe.

## Fitur baru

- **Audio:** konversi ke MP3/FLAC/OGG/Opus/M4A/WAV, ekstrak aliran audio tanpa encode ulang, normalisasi volume ke -16 LUFS, percepat/perlambat pemutaran.
- **Video:** konversi container (remux tanpa encode ulang, atau encode ulang ke H.264/VP9), ubah ukuran ke 480p-2160p, putar, hapus audio, simpan satu frame sebagai JPG/PNG/WebP.
- **Gambar:** ubah ukuran ke lebar tetap, konversi ke JPG/PNG/WebP.
- **Subtitle:** konversi antara SRT, WebVTT, dan ASS.
- **Parameter alat bertipe.** Setiap alat punya parameter eksplisit; ekstensi file output masuk daftar putih.

## Perbaikan bug

- **In transit dan Antrean terpisah.** Item antre tidak lagi tampil di bagian In transit.
- **Antrean pulih sendiri.** Item antre atau yang menunggu retry langsung mulai begitu slot konkurensi kosong, tanpa menunggu pemicu eksternal.
- **Hitung mundur relay terlihat.** Baris antre menampilkan fase retry/backoff secara inline.
- **Progress di mana-mana.** Persen, byte terunduh / total, kecepatan, dan ETA tampil di baris aktif, plus strip agregat untuk seluruh antrean.

## v0.6.1

Nama baru untuk input beranda; tidak ada perubahan fungsi.

## Peningkatan

- **Getup.** Input di beranda kini bernama Getup di seluruh UI, dokumentasi, dan catatan rilis.

## v0.6.0

Ketik pencarian, potong klip, dan rapikan pustaka.

## Fitur baru

- **Pencarian YouTube di Getup.** Ketik pencarian biasa, bukan tautan; Getta menampilkan hasil teratas dan kamu pilih entri yang ingin diambil.
- **Potong video.** Menu Alat baru: potong klip (mulai + durasi dalam detik) dari file video atau audio apa pun.
- **Rapikan pustaka.** Setiap entri pustaka bisa menyalin URL sumbernya atau dihapus dari pustaka; file tetap di disk.

## v0.5.0

Unduhan yang terputus kembali, dan antrean bisa diatur ulang.

## Fitur baru

- **Pemulihan terputus.** Jika Getta ditutup atau aplikasi mati di tengah unduhan, saat dibuka tampil dialog untuk melanjutkan unduhan yang belum selesai dari file `.part`.
- **Urutan antrean manual.** Item menunggu punya tombol naik dan turun di manifest; scheduler menjalankannya sesuai urutanmu.
- **Pisahkan per bab.** Opsional: unduh bab-bab sebagai file terpisah (yt-dlp).
- **Live dari awal.** Opsional: putar live streaming dari awal (yt-dlp).

## v0.4.1

Polish native dan pengalaman yang lebih tenang dan cepat.

## Fitur baru

- **Tutup ke tray.** Opsi: tombol tutup menyembunyikan Getta ke tray alih-alih keluar; kembalikan kapan saja lewat ikon tray.

## Peningkatan

- **Chip status mesin.** Chip sidebar kini menampilkan status "memeriksa" sampai pengecekan mesin selesai, bukan "engine ready" yang menyesatkan.
- **Latar jendela.** Latar native jendela sekarang warna paper hangat, bukan hijau gelap yang tersisa.
- **String lebih rapi.** Placeholder tak terpakai dihapus dari berkas locale.

## v0.4.0

Halaman dukung tersedia dengan semua cara mendukung Getta, dan hyperlink eksternal kembali berfungsi.

## Fitur baru

- **Dukung Getta.** Halaman dukung baru dengan GitHub Sponsors, Saweria, SociaBuzz, dan BagiBagi. Buka dari sidebar, halaman Dukung, atau Tentang.

## Perbaikan bug

- **Hyperlink eksternal mati.** Tautan yang membuka browser sistem sekarang berfungsi di mana pun (Tentang, sidebar): GitHub, rilis, issues, dan tautan sponsor.

## Peningkatan

- **Thumbnail pustaka.** Kartu sekarang memudar dengan lembut di atas placeholder shimmer alih-alih muncul tiba-tiba.

## v0.3.3

Login situs kembali berfungsi, progres sekarang terlihat hidup, dan kasus-kasus edge dari lapangan diperbaiki.

## Fitur baru

- **Dukungan file cookie.** Pilih ekspor `cookies.txt` di Pengaturan, Mesin; file ini diutamakan daripada membaca cookie dari browser.
- **Progress bar agregat.** Layar antrean menampilkan satu progress bar keseluruhan di atas manifest, dihitung berdasarkan byte bila diketahui.

## Peningkatan

- **Error yang bisa dimengerti.** Kegagalan mesin dipetakan menjadi panduan yang bisa ditindaklanjuti, bukan dump stack yt-dlp mentah.
- **Tautan instance kedua.** Tautan getta:// yang dikirim ke launch kedua diteruskan ke aplikasi yang sedang berjalan, bukan diabaikan.

## Perbaikan bug

- **Kegagalan DPAPI Chrome 127+.** Edge dan Chrome tidak lagi bisa dibaca pihak ketiga; Getta kini membimbing pengguna dan menerima cookies.txt sebagai jalur resmi.
- **Resume menghormati concurrency.** Melanjutkan unduhan yang dijeda akan mengantrekannya sesuai batas, bukan langsung melompat.
- **Enqueue deep-link ganda.** Menjalankan aplikasi lewat getta:// saat aplikasi sedang berjalan bisa mengantrekankan URL yang sama dua kali.

## v0.3.2

Tidak ada lagi jendela console liar saat Getta berjalan.

## Perbaikan bug

- **Console flash.** Setiap pengecekan mesin memanggil proses console di Windows, sehingga terminal jendela muncul sekejap saat aplikasi dibuka, setiap buka Settings atau cek mesin, dan saat pindah halaman. Semua proses anak sekarang dibuat tanpa jendela console.

## v0.3.1

Tidak ada lagi terminal di belakang aplikasi.

## Perbaikan bug

- **Terminal liar di Windows.** Build rilis kini mendeklarasikan subsistem GUI Windows, jadi tidak ada console window terbuka di belakang Getta dan menutupnya tidak lagi mematikan aplikasi.

## v0.3.0

Redesain editorial dan kumpulan fitur besar.

## Fitur baru

- **Redesain editorial.** Sidebar baru bernomor, palet bone hangat dengan aksen cobalt, tipografi Fraunces, daftar unduhan bergaya manifest.
- **Pustaka.** Unduhan selesai tampil sebagai grid; putar video, audio, dan gambar langsung di aplikasi, atau tampilkan di file manager.
- **Command palette.** Ctrl/Cmd+K membuka launcher fuzzy: lompat ke halaman mana pun, atau jalankan aksi seperti jeda semua, lanjutkan semua, bersihkan selesai, dan unduh dari clipboard.
- **Alat.** Meja kerja lokal: Video ke MP3, Video ke GIF, Kompres video dengan H.264, ditenagai FFmpeg yang sudah kamu punya.
- **Pemilih daftar putar.** Playlist dianalisis dengan daftar ceklis; unduh semuanya atau hanya entri yang kamu mau, dengan format terpilih.
- **Onboarding.** Wizard peluncuran pertama mengatur bahasa dan tema, memasang mesin unduhan, dan memilih folder tujuan.
- **Progres real-time.** Sparkline kecepatan, ETA live, fase transfer, dan strip agregat di atas antrean.
- **Global hotkey.** Ctrl/Cmd+Shift+D mengambil dari clipboard dari mana pun.
- **Deep link.** Tautan getta:// membuka Getta dan mengantrekan URL-nya.
- **Autostart.** Opsi menjalankan Getta saat sistem menyala di Pengaturan.

## Peningkatan

- Tampilan antrean kini terbagi (Dalam perjalanan, Menunggu, Terkirim, Gagal) dengan jumlah per bagian.
- Baris statistik di Beranda: file tersimpan dan total byte yang diambil.
- Notifikasi toast lebih sederhana di tengah bawah.

## v0.2.0

Desktop terasa seperti aplikasi native. Mobile tidak lagi direncanakan.

## Fitur baru

- **System tray.** Getta menambahkan ikon di system tray: klik kiri membuka/menyembunyikan window, klik kanan membuka menu dengan Tampilkan dan Keluar. Label mengikuti bahasa yang diatur.

## Peningkatan

- **Hanya desktop.** Rencana mobile dibatalkan; dokumentasi kini menyatakan Windows, macOS, dan Linux saja.
- **Versi di Tentang.** Layar Tentang membaca versi dari manifest paket, bukan string tetap.
- **Repository lebih ramping.** Set ikon Android dan iOS yang tidak terpakai dari generasi awal dihapus.

## v0.1.1

Perbaikan untuk layar kosong saat pertama dibuka.

## Perbaikan bug

- **Window kosong.** Aplikasi crash saat startup karena modul bahasa memakai rune Svelte 5 di file TypeScript biasa yang tidak pernah dikompilasi. Modulnya sekarang dikompilasi sebagai modul Svelte dan aplikasi tampil normal.

## v0.1.0

Rilis publik pertama. Tempel tautan, ambil filenya.

## Fitur baru

- **Getup di Beranda.** Satu kolom input menangani tautan tunggal, banyak tautan sekaligus, dan URL file langsung, dengan deteksi platform, pratinjau media, pemilih kualitas, serta mode audio/video saja.
- **Mesin unduhan.** Unduhan lokal berjalan lewat yt-dlp dan FFmpeg. Getta bisa memasang dan memverifikasi keduanya sendiri di Windows dan macOS; di Linux memakai paket dari distro.
- **Antrean dengan resume.** Antrean persisten dengan jeda, lanjutkan, batal, coba ulang dengan backoff, kecepatan live, ETA, dan label platform per situs. Jumlah unduhan bersamaan, jumlah koneksi, dan coba ulang bisa diatur.
- **Riwayat dan tampilkan.** Unduhan selesai terdaftar, bisa diunduh ulang, ditampilkan di file manager, atau dihapus.
- **UI dwibahasa.** Bahasa Inggris dan Bahasa Indonesia di semua layar, plus tema terang, gelap, dan sistem.
- **Tanpa akun, tanpa telemetri.** Getta tidak menghubungi server mana pun. Unduhan langsung dari situs ke diskmumu lewat mesin unduhan.
