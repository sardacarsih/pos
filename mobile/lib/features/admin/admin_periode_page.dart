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
                  final ditutup = _bagian.keys
                      .where((id) => jadwal.rentang(id)['ditutup'] == true)
                      .length;
                  return ListTile(
                    title: Text(jadwal.bulan),
                    subtitle: Text('${3 - ditutup} terbuka · $ditutup ditutup'),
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
          for (final bagian in _bagian.entries)
            Card(
              child: Column(
                children: [
                  ListTile(
                    title: Text(bagian.value),
                    subtitle: Text(
                      _jadwal.rentang(bagian.key)['ditutup'] == true
                          ? 'Ditutup'
                          : 'Terbuka',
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
                      onTap: _jadwal.rentang(bagian.key)['ditutup'] == true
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
