String? _token;

String? loadSessionToken() => _token;

void saveSessionToken(String token) {
  _token = token;
}

void clearSessionToken() {
  _token = null;
}
