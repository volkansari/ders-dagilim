import 'package:flutter/foundation.dart';
import 'package:universal_html/html.dart' as html;

String? loadSessionToken() {
  try {
    return html.window.sessionStorage['dersdagilim-token'];
  } catch (error) {
    debugPrint('Oturum anahtarı okunamadı: $error');
    return null;
  }
}

void saveSessionToken(String token) {
  try {
    html.window.sessionStorage['dersdagilim-token'] = token;
  } catch (error) {
    debugPrint('Oturum anahtarı saklanamadı: $error');
  }
}

void clearSessionToken() {
  try {
    html.window.sessionStorage.remove('dersdagilim-token');
  } catch (error) {
    debugPrint('Oturum anahtarı silinemedi: $error');
  }
}
