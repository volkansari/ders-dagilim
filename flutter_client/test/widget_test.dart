import 'package:dersdagilim_web/main.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('masaüstü bağlantı istemcisi açılır', (tester) async {
    await tester.pumpWidget(const DersDagilimWeb());

    expect(find.text('Ders Dağılım'), findsOneWidget);
    expect(find.text('Masaüstü bağlantısı'), findsOneWidget);
    expect(find.text('Eşleştir'), findsOneWidget);
  });
}
