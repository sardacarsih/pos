import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:kopkar_pos/core/api.dart';
import 'package:kopkar_pos/core/providers.dart';
import 'package:kopkar_pos/features/admin/admin_periode_page.dart';

class _ApiPeriode extends ApiClient {
  _ApiPeriode() : super(baseUrl: 'http://localhost', store: SecureTokenStore());

  final kiriman = <Map<String, dynamic>>[];
  final pengosongan = <Map<String, dynamic>>[];
  bool adaTransaksi = true;
  static const pesan = 'Jadwal Desember tidak berkesinambungan.';
  final jadwal = <String, dynamic>{
    'periode': 202601,
    'bulan': 'Januari',
    'remise1': {'dari': '2026-01-01', 'sampai': '2026-01-15', 'ditutup': false},
    'remise2': {'dari': null, 'sampai': null, 'ditutup': true},
    'bulanan': {'dari': null, 'sampai': null, 'ditutup': false},
  };

  @override
  Future<dynamic> get(String p, {Map<String, dynamic>? q}) async => [jadwal];

  @override
  Future<dynamic> delete(
    String p, {
    Object? body,
    Map<String, String>? headers,
  }) async {
    expect(p, '/api/v1/admin/pengaturan-periode/202601');
    pengosongan.add(body! as Map<String, dynamic>);
    if (adaTransaksi) {
      throw ApiException('Periode sudah dipakai transaksi.', status: 409);
    }
    return {
      ...jadwal,
      'remise1': {'dari': null, 'sampai': null, 'ditutup': false},
    };
  }

  @override
  Future<dynamic> patch(String p, {Object? body}) async {
    expect(p, '/api/v1/admin/pengaturan-periode/202601');
    kiriman.add(body! as Map<String, dynamic>);
    if (kiriman.length == 1) {
      return {
        'status': 'perlu_konfirmasi',
        'peringatan': [pesan],
      };
    }
    return {
      'status': 'disimpan',
      'jadwal': {
        ...jadwal,
        'remise1': {'dari': null, 'sampai': '2026-01-15', 'ditutup': false},
      },
    };
  }
}

void main() {
  testWidgets(
    'periode tertutup hanya dibaca dan peringatan perlu dikonfirmasi',
    (t) async {
      final api = _ApiPeriode();
      await t.pumpWidget(
        ProviderScope(
          overrides: [apiProvider.overrideWithValue(api)],
          child: const MaterialApp(home: AdminPeriodePage()),
        ),
      );
      await t.pumpAndSettle();
      await t.tap(find.text('Januari'));
      await t.pumpAndSettle();
      expect(find.text('Ditutup'), findsOneWidget);
      expect(find.byIcon(Icons.lock), findsOneWidget);
      expect(find.byIcon(Icons.lock_open_outlined), findsOneWidget);
      expect(find.text('Kosongkan jadwal'), findsNothing);
      expect(find.byIcon(Icons.edit_outlined), findsNWidgets(4));

      await t.tap(find.text('1 Jan 2026'));
      await t.pumpAndSettle();
      await t.tap(find.text('Kosongkan tanggal'));
      await t.pumpAndSettle();
      await t.tap(find.text('Simpan'));
      await t.pumpAndSettle();
      expect(find.text(_ApiPeriode.pesan), findsOneWidget);
      expect(api.kiriman.single['tanggal'], isNull);
      expect(api.kiriman.single['konfirmasi'], isEmpty);

      await t.tap(find.text('Tetap simpan'));
      await t.pumpAndSettle();
      expect(api.kiriman.last['konfirmasi'], [_ApiPeriode.pesan]);
      expect(find.text('1 Jan 2026'), findsNothing);
      expect(find.text('Tanggal periode tersimpan.'), findsOneWidget);
    },
  );

  testWidgets(
    'pengosongan meminta konfirmasi dan mempertahankan jadwal jika ditolak',
    (t) async {
      final api = _ApiPeriode();
      api.jadwal['remise2'] = {'dari': null, 'sampai': null, 'ditutup': false};
      await t.pumpWidget(
        ProviderScope(
          overrides: [apiProvider.overrideWithValue(api)],
          child: const MaterialApp(home: AdminPeriodePage()),
        ),
      );
      await t.pumpAndSettle();
      await t.tap(find.text('Januari'));
      await t.pumpAndSettle();

      Future<void> kosongkan() async {
        await t.tap(find.text('Kosongkan jadwal'));
        await t.pumpAndSettle();
        expect(api.pengosongan.length, api.adaTransaksi ? 0 : 1);
        await t.tap(find.widgetWithText(FilledButton, 'Kosongkan jadwal'));
        await t.pumpAndSettle();
      }

      await kosongkan();
      expect(find.text('Periode sudah dipakai transaksi.'), findsOneWidget);
      expect(find.text('1 Jan 2026'), findsOneWidget);
      expect(api.pengosongan.single['remise1'], api.jadwal['remise1']);

      api.adaTransaksi = false;
      await kosongkan();
      expect(find.text('1 Jan 2026'), findsNothing);
      expect(find.text('Januari 2026'), findsOneWidget);
      expect(find.text('Kosongkan jadwal'), findsNothing);
    },
  );
}
