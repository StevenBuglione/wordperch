import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/domain/news.dart';

void main() {
  test(
    'a waiting reply says what the server says, never a number of its own',
    () {
      const body =
          'It talks about Wide up to a later chapter, so it opens when you get there.';
      final news = News(
        InboxItem.fromJson({
          'id': 'kept-waits',
          'kind': 'reply',
          'title': 'A reply waits for a later chapter',
          'body': body,
          'at': 1,
          'waitsFor': 3,
          'unread': true,
        }),
      );
      expect(news.body, body);
      expect('${news.title} ${news.body}', isNot(contains('3')));
    },
  );
}
