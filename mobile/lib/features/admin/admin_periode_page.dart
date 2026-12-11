import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:intl/intl.dart';

import '../../core/api.dart';
import '../../core/providers.dart';

const _endpoint = '/api/v1/admin/pengaturan-periode';
const _bagian = {
  'remise1': 'Remise 1',
  'remise2': 'Remise 2',
  'bulanan': 'Bulanan',
};
const _batas = {'dari': 'Mulai', 'sampai': 'Selesai'};

String _tanggalTampil(String? tanggal) {
  if (tanggal == null) return '—';
  final date = DateTime.parse(tanggal);
  const bulan = [
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'Mei',
    'Jun',
    'Jul',
    'Agu',
    'Sep',
    'Okt',
    'Nov',
    'Des',
  ];
  return '${date.day} ${bulan[date.month - 1]} ${date.year}';
}

String _statusRentang(Map<String, dynamic> rentang) {
  if (rentang['ditutup'] == true) return 'Ditutup';
  final dari = rentang['dari'] != null;
  final sampai = rentang['sampai'] != null;
  if (dari && sampai) return 'Terbuka';
  return dari || sampai ? 'Belum lengkap' : 'Belum diatur';
}

class _LabelStatusRentang extends StatelessWidget {
  const _LabelStatusRentang({required this.status});
  final String status;

  @override
  Widget build(BuildContext context) {
    if (status != 'Terbuka' && status != 'Ditutup') return Text(status);
    final ditutup = status == 'Ditutup';
    final warna = Theme.of(context).colorScheme;
    final teks = ditutup ? warna.onSecondaryContainer : warna.onSurface;
    return Align(
      alignment: AlignmentDirectional.centerStart,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
        decoration: BoxDecoration(
          color: ditutup ? warna.secondaryContainer : null,
          border: ditutup ? null : Border.all(color: warna.outline),
          borderRadius: BorderRadius.circular(ditutup ? 5 : 16),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              ditutup ? Icons.lock : Icons.lock_open_outlined,
              size: 15,
              color: teks,
            ),
            const SizedBox(width: 5),
            Flexible(
              child: Text(status, style: TextStyle(color: teks)),
            ),
          ],
        ),
      ),
    );
  }
}

class _Jadwal {
  const _Jadwal(this.data);
  final Map<String, dynamic> data;

  int get periode => data['periode'] as int;
  String get bulan => data['bulan'] as String;
  Map<String, dynamic> rentang(String id) => data[id] as Map<String, dynamic>;
}

class AdminPeriodePage extends ConsumerStatefulWidget {
  const AdminPeriodePage({super.key});

  @override
  ConsumerState<AdminPeriodePage> createState() => _AdminPeriodePageState();
}

class _AdminPeriodePageState extends ConsumerState<AdminPeriodePage> {
  int _tahun = DateTime.now().toUtc().add(const Duration(hours: 7)).year;
  List<_Jadwal> _jadwal = [];
  bool _memuat = true;
  String? _galat;

  @override
  void initState() {
    super.initState();
    _muat();
  }

  Future<void> _muat() async {
    setState(() {
      _memuat = true;
      _galat = null;
    });
    try {
      final data =
          await ref.read(apiProvider).get(_endpoint, q: {'tahun': _tahun})
              as List;
      if (!mounted) return;
      setState(() {
        _jadwal = data
            .map((row) => _Jadwal(row as Map<String, dynamic>))
            .toList();
        _memuat = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _galat = e.toString();
        _memuat = false;
      });
    }
  }

  void _buka(_Jadwal jadwal) {
    final api = ref.read(apiProvider);
    Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => _DetailPeriode(
          jadwal: jadwal,
          api: api,
          onSimpan: (terbaru) {
            if (!mounted) return;
            setState(() {
              _jadwal = _jadwal
                  .map((row) => row.periode == terbaru.periode ? terbaru : row)
                  .toList();
            });
          },
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('Pengaturan Periode'),
      actions: [
        IconButton(
          tooltip: 'Muat ulang',
          onPressed: _memuat ? null : _muat,
          icon: const Icon(Icons.refresh),
        ),
      ],
    ),
    body: SafeArea(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
            child: DropdownButtonFormField<int>(
              initialValue: _tahun,
              decoration: const InputDecoration(labelText: 'Tahun'),
              items: [
                for (var tahun = 2100; tahun >= 2000; tahun--)
                  DropdownMenuItem(value: tahun, child: Text('$tahun')),
              ],
              onChanged: _memuat
                  ? null
                  : (tahun) {
                      if (tahun == null || tahun == _tahun) return;
                      _tahun = tahun;
                      _muat();
                    },
            ),
          ),
          if (_memuat)
            const Expanded(child: Center(child: CircularProgressIndicator()))
          else if (_galat case final pesan?)
            Padding(
              padding: const EdgeInsets.all(16),
              child: Text(
                pesan,
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            )
          else
            Expanded(
              child: ListView.builder(
                itemCount: _jadwal.length,
                itemBuilder: (_, index) {
                  final jadwal = _jadwal[index];
                  final status = _bagian.keys
                      .map(jadwal.rentang)
                      .map(_statusRentang);
                  final ditutup = status.where((s) => s == 'Ditutup').length;
                  final terbuka = status.where((s) => s == 'Terbuka').length;
                  final belumSiap = 3 - ditutup - terbuka;
                  return ListTile(
                    title: Text(jadwal.bulan),
                    subtitle: Text(
                      '$terbuka terbuka · $ditutup ditutup · $belumSiap belum siap',
                    ),
                    trailing: const Icon(Icons.chevron_right),
                    onTap: () => _buka(jadwal),
                  );
                },
              ),
            ),
        ],
      ),
    ),
  );
}

class _DetailPeriode extends StatefulWidget {
  const _DetailPeriode({
    required this.jadwal,
    required this.api,
    required this.onSimpan,
  });
  final ValueChanged<_Jadwal> onSimpan;
  final _Jadwal jadwal;
  final ApiClient api;

  @override
  State<_DetailPeriode> createState() => _DetailPeriodeState();
}

class _DetailPeriodeState extends State<_DetailPeriode> {
  late _Jadwal _jadwal = widget.jadwal;
  bool _memproses = false;

  bool get _bisaKosongkan {
    final rentang = _bagian.keys.map(_jadwal.rentang);
    return rentang.every((r) => r['ditutup'] == false) &&
        rentang.any((r) => r['dari'] != null || r['sampai'] != null);
  }

  Future<void> _kosongkan() async {
    final setuju = await showDialog<bool>(
      context: context,
      builder: (dialog) => AlertDialog(
        title: Text('Kosongkan jadwal ${_jadwal.bulan}?'),
        content: const Text(
          'Semua tanggal Remise 1, Remise 2, dan Bulanan akan dikosongkan. Baris bulan tetap tersedia.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialog),
            child: const Text('Batal'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(dialog, true),
            child: const Text('Kosongkan jadwal'),
          ),
        ],
      ),
    );
    if (!mounted || setuju != true) return;
    setState(() => _memproses = true);
    try {
      final data = await widget.api.delete(
        '$_endpoint/${_jadwal.periode}',
        body: {
          for (final bagian in _bagian.keys) bagian: _jadwal.rentang(bagian),
        },
      ) as Map<String, dynamic>;
      final terbaru = _Jadwal(data);
      widget.onSimpan(terbaru);
      if (!mounted) return;
      setState(() => _jadwal = terbaru);
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Jadwal periode dikosongkan.')),
      );
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(e.toString())));
      }
    } finally {
      if (mounted) setState(() => _memproses = false);
    }
  }

  Future<void> _ubah(String bagian, String batas) async {
    final hasil = await showDialog<_Jadwal>(
      context: context,
      barrierDismissible: false,
      builder: (_) => _EditTanggal(
        api: widget.api,
        jadwal: _jadwal,
        bagian: bagian,
        batas: batas,
      ),
    );
    if (!mounted || hasil == null) return;
    setState(() => _jadwal = hasil);
    widget.onSimpan(hasil);
    ScaffoldMessenger.of(
      context,
    ).showSnackBar(const SnackBar(content: Text('Tanggal periode tersimpan.')));
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: Text('${_jadwal.bulan} ${_jadwal.periode ~/ 100}')),
    body: SafeArea(
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          if (_bisaKosongkan)
            OutlinedButton.icon(
              onPressed: _memproses ? null : _kosongkan,
              icon: const Icon(Icons.delete_outline),
              label: Text(_memproses ? 'Memproses…' : 'Kosongkan jadwal'),
            ),
          for (final bagian in _bagian.entries)
            Card(
              child: Column(
                children: [
                  ListTile(
                    title: Text(bagian.value),
                    subtitle: _LabelStatusRentang(
                      status: _statusRentang(_jadwal.rentang(bagian.key)),
                    ),
                  ),
                  for (final batas in _batas.entries)
                    ListTile(
                      title: Text(batas.value),
                      subtitle: Text(
                        _tanggalTampil(
                          _jadwal.rentang(bagian.key)[batas.key] as String?,
                        ),
                      ),
                      trailing: _jadwal.rentang(bagian.key)['ditutup'] == true
                          ? null
                          : const Icon(Icons.edit_outlined),
                      onTap:
                          _memproses ||
                              _jadwal.rentang(bagian.key)['ditutup'] == true
                          ? null
                          : () => _ubah(bagian.key, batas.key),
                    ),
                ],
              ),
            ),
        ],
      ),
    ),
  );
}

class _EditTanggal extends StatefulWidget {
  const _EditTanggal({
    required this.api,
    required this.jadwal,
    required this.bagian,
    required this.batas,
  });
  final ApiClient api;
  final _Jadwal jadwal;
  final String bagian;
  final String batas;

  @override
  State<_EditTanggal> createState() => _EditTanggalState();
}

class _EditTanggalState extends State<_EditTanggal> {
  late String? _tanggal =
      widget.jadwal.rentang(widget.bagian)[widget.batas] as String?;
  List<String> _peringatan = [];
  String? _galat;
  bool _menyimpan = false;

  void _pilih(String? tanggal) => setState(() {
    _tanggal = tanggal;
    _peringatan = [];
    _galat = null;
  });

  Future<void> _kalender() async {
    final pilihan = await showDatePicker(
      context: context,
      initialDate: _tanggal == null
          ? DateTime(widget.jadwal.periode ~/ 100, widget.jadwal.periode % 100)
          : DateTime.parse(_tanggal!),
      firstDate: DateTime(1),
      lastDate: DateTime(9999, 12, 31),
    );
    if (mounted && pilihan != null) {
      _pilih(DateFormat('yyyy-MM-dd').format(pilihan));
    }
  }

  Future<void> _simpan() async {
    setState(() {
      _menyimpan = true;
      _galat = null;
    });
    try {
      final hasil = await widget.api.patch(
        '$_endpoint/${widget.jadwal.periode}',
        body: {
          'bagian': widget.bagian,
          'batas': widget.batas,
          'tanggal': _tanggal,
          'sebelumnya': widget.jadwal.rentang(widget.bagian),
          'konfirmasi': _peringatan,
        },
      ) as Map<String, dynamic>;
      if (!mounted) return;
      if (hasil['status'] == 'perlu_konfirmasi') {
        setState(
          () => _peringatan = List<String>.from(hasil['peringatan'] as List),
        );
      } else {
        Navigator.of(context)
            .pop(_Jadwal(hasil['jadwal'] as Map<String, dynamic>));
      }
    } catch (e) {
      if (mounted) setState(() => _galat = e.toString());
    } finally {
      if (mounted) setState(() => _menyimpan = false);
    }
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: !_menyimpan,
    child: AlertDialog(
      scrollable: true,
      title: Text('${_bagian[widget.bagian]} · ${_batas[widget.batas]}'),
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          OutlinedButton.icon(
            onPressed: _menyimpan ? null : _kalender,
            icon: const Icon(Icons.calendar_month),
            label: Text(
              _tanggal == null ? 'Pilih tanggal' : _tanggalTampil(_tanggal),
            ),
          ),
          if (_tanggal != null)
            TextButton(
              onPressed: _menyimpan ? null : () => _pilih(null),
              child: const Text('Kosongkan tanggal'),
            ),
          if (_peringatan.isNotEmpty) ...[
            const Text('Jadwal tidak berkesinambungan. Tetap simpan?'),
            for (final pesan in _peringatan) Text(pesan),
          ],
          if (_galat case final pesan?)
            Text(
              pesan,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: _menyimpan ? null : () => Navigator.of(context).pop(),
          child: const Text('Batal'),
        ),
        FilledButton(
          onPressed: _menyimpan ? null : _simpan,
          child: Text(
            _menyimpan
                ? 'Menyimpan…'
                : _peringatan.isEmpty
                ? 'Simpan'
                : 'Tetap simpan',
          ),
        ),
      ],
    ),
  );
}
