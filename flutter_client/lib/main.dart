import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;
import 'package:universal_html/html.dart' as html;

import 'session_token_stub.dart'
    if (dart.library.js_interop) 'session_token_web.dart' as session_token;

void main() {
  runApp(const DersDagilimWeb());
}

class DersDagilimWeb extends StatelessWidget {
  const DersDagilimWeb({super.key});

  @override
  Widget build(BuildContext context) => MaterialApp(
        title: 'Ders Dağılım',
        theme: ThemeData(
          colorScheme: ColorScheme.fromSeed(seedColor: const Color(0xff176b4d)),
          useMaterial3: true,
        ),
        home: const BridgePage(),
      );
}

class BridgePage extends StatefulWidget {
  const BridgePage({super.key});

  @override
  State<BridgePage> createState() => _BridgePageState();
}

class _BridgePageState extends State<BridgePage> {
  final _apiController = TextEditingController(text: 'http://127.0.0.1:41731');
  final _codeController = TextEditingController();
  String? _token;
  String? _message;
  bool _busy = false;
  bool _paired = false;
  bool _syncEnabled = false;
  bool _hasProgram = false;
  Timer? _statusTimer;

  @override
  void initState() {
    super.initState();
    _token = session_token.loadSessionToken();
    _statusTimer = Timer.periodic(
      const Duration(seconds: 2),
      (_) => unawaited(_refresh()),
    );
    WidgetsBinding.instance.addPostFrameCallback((_) => unawaited(_refresh()));
  }

  Uri get _api => Uri.parse(_apiController.text.trim());

  Map<String, String> get _headers => {
        'Content-Type': 'application/json',
        if (_token != null) 'Authorization': 'Bearer $_token',
      };

  Future<void> _refresh() async {
    try {
      final response = await http.get(_api.resolve('/api/status'));
      if (response.statusCode != 200) {
        throw Exception(
          'Masaüstü uygulaması yanıt vermedi (${response.statusCode}).',
        );
      }
      final status = jsonDecode(response.body) as Map<String, dynamic>;
      if (!mounted) return;
      setState(() {
        _paired = status['paired'] == true;
        _syncEnabled = status['sync_enabled'] == true;
        _hasProgram = status['has_program'] == true;
        final importError = status['import_error'] as String?;
        if (importError != null) _message = importError;
        if (_paired && _token == null) {
          _message =
              'Masaüstü başka bir oturumla eşleştirilmiş. Yeniden eşleştirmek için Web Köprüsü’nü yeniden başlatın.';
        }
      });
    } catch (error) {
      if (!mounted) return;
      setState(
        () => _message =
            'Masaüstü köprüsüne ulaşılamadı. Uygulamada Web Köprüsü açık mı?\n$error',
      );
    }
  }

  Future<void> _pair() async {
    setState(() => _busy = true);
    try {
      final response = await http.post(
        _api.resolve('/api/pair'),
        headers: _headers,
        body: jsonEncode({'code': _codeController.text.trim()}),
      );
      final result = jsonDecode(response.body) as Map<String, dynamic>;
      if (response.statusCode != 200) {
        throw Exception(result['error'] ?? 'Eşleştirme başarısız.');
      }
      final token = result['token'] as String?;
      if (token == null || token.isEmpty) {
        throw Exception('Masaüstü uygulaması oturum anahtarı döndürmedi.');
      }
      if (!mounted) return;
      setState(() {
        _token = token;
        session_token.saveSessionToken(token);
        _message = 'Masaüstü uygulamasıyla eşleştirildi.';
      });
      await _refresh();
    } catch (error) {
      if (mounted) setState(() => _message = 'Eşleştirme yapılamadı: $error');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _sendProgram() async {
    setState(() => _busy = true);
    try {
      final selection = await FilePicker.platform.pickFiles(
        type: FileType.custom,
        allowedExtensions: const ['dprg'],
        withData: true,
      );
      if (selection == null) return;
      final Uint8List? bytes = selection.files.single.bytes;
      if (bytes == null) throw Exception('Seçilen dosya okunamadı.');

      final response = await http.post(
        _api.resolve('/api/program'),
        headers: _headers,
        body: jsonEncode({'dprg_base64': base64Encode(bytes)}),
      );
      final result = jsonDecode(response.body) as Map<String, dynamic>;
      if (response.statusCode != 202) {
        throw Exception(result['error'] ?? 'Program gönderilemedi.');
      }
      if (!mounted) return;
      setState(
        () => _message =
            'Program masaüstüne gönderildi. İçe aktarmayı masaüstü uygulamasında onaylayın.',
      );
      await _refresh();
    } catch (error) {
      if (mounted) setState(() => _message = 'Program gönderilemedi: $error');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _receiveProgram() async {
    setState(() => _busy = true);
    try {
      final response = await http.get(
        _api.resolve('/api/program'),
        headers: _headers,
      );
      final result = jsonDecode(response.body) as Map<String, dynamic>;
      if (response.statusCode != 200) {
        throw Exception(result['error'] ?? 'Program indirilemedi.');
      }
      final bytes = base64Decode(result['dprg_base64'] as String);
      final blob = html.Blob([bytes], 'application/octet-stream');
      final url = html.Url.createObjectUrlFromBlob(blob);
      html.AnchorElement(href: url)
        ..setAttribute('download', 'dersdagilim.dprg')
        ..click();
      html.Url.revokeObjectUrl(url);
      if (!mounted) return;
      setState(() => _message = 'Program indirildi.');
    } catch (error) {
      if (mounted) setState(() => _message = 'Program indirilemedi: $error');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _disconnect() {
    setState(() {
      _token = null;
      session_token.clearSessionToken();
      _paired = false;
      _message =
          'Bu oturumdan çıkış yapıldı. Yeni eşleştirme için masaüstü Web Köprüsü’nü yeniden başlatın.';
    });
  }

  @override
  void dispose() {
    _statusTimer?.cancel();
    _apiController.dispose();
    _codeController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Scaffold(
      appBar: AppBar(title: const Text('Ders Dağılım')),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: ListView(
            padding: const EdgeInsets.all(24),
            shrinkWrap: true,
            children: [
              Text('Masaüstü bağlantısı', style: theme.textTheme.headlineSmall),
              const SizedBox(height: 8),
              const Text(
                'Bu Flutter istemcisi, aynı bilgisayardaki Ders Dağılım uygulamasına bağlanır.',
              ),
              const SizedBox(height: 24),
              TextField(
                controller: _apiController,
                decoration: const InputDecoration(
                  labelText: 'Masaüstü uygulaması adresi',
                  border: OutlineInputBorder(),
                ),
                onSubmitted: (_) => _refresh(),
              ),
              const SizedBox(height: 8),
              Align(
                alignment: Alignment.centerRight,
                child: TextButton.icon(
                  onPressed: _busy ? null : _refresh,
                  icon: const Icon(Icons.refresh),
                  label: const Text('Bağlantıyı denetle'),
                ),
              ),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text('Eşleştirme', style: theme.textTheme.titleMedium),
                      const SizedBox(height: 12),
                      TextField(
                        controller: _codeController,
                        keyboardType: TextInputType.number,
                        maxLength: 6,
                        decoration: const InputDecoration(
                          labelText: 'Masaüstündeki 6 haneli kod',
                          border: OutlineInputBorder(),
                        ),
                      ),
                      Row(
                        children: [
                          FilledButton(
                            onPressed: _busy ? null : _pair,
                            child: const Text('Eşleştir'),
                          ),
                          const SizedBox(width: 8),
                          if (_paired)
                            TextButton(
                              onPressed: _disconnect,
                              child: const Text('Bağlantıyı kes'),
                            ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 12),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        'Senkronizasyon',
                        style: theme.textTheme.titleMedium,
                      ),
                      const SizedBox(height: 8),
                      Text(_paired ? 'Eşleştirildi' : 'Eşleştirme bekleniyor'),
                      Text(
                        _syncEnabled
                            ? 'Masaüstü uygulamasında izin açık'
                            : 'Senkronizasyon için masaüstü uygulamasında izin verin',
                      ),
                      const SizedBox(height: 12),
                      Wrap(
                        spacing: 8,
                        runSpacing: 8,
                        children: [
                          FilledButton.tonalIcon(
                            onPressed: _busy || !_paired || !_syncEnabled
                                ? null
                                : _sendProgram,
                            icon: const Icon(Icons.upload_file),
                            label: const Text('Programı masaüstüne gönder'),
                          ),
                          FilledButton.icon(
                            onPressed: _busy ||
                                    !_paired ||
                                    !_syncEnabled ||
                                    !_hasProgram
                                ? null
                                : _receiveProgram,
                            icon: const Icon(Icons.download),
                            label: const Text('Masaüstünden indir'),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
              if (_busy) const LinearProgressIndicator(),
              if (_message != null) ...[
                const SizedBox(height: 12),
                SelectableText(_message!),
              ],
              const SizedBox(height: 16),
              const Text(
                'Program verisi yalnızca yerel masaüstü uygulamasıyla paylaşılır. '
                'İçe aktarma masaüstünde ayrıca onaylanır.',
              ),
            ],
          ),
        ),
      ),
    );
  }
}
