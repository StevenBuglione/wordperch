import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../kit.dart';
import '../../presets.dart';

class AskWelcome extends StatelessWidget {
  const AskWelcome(
    this.d,
    this.title,
    this.contextName,
    this.composer,
    this.scope,
    this.clear,
    this.voice,
    this.typeOnTv,
    this.send, {
    super.key,
  });
  final Display d;
  final String title, contextName;
  final Widget composer;
  final VoidCallback scope, clear, voice, typeOnTv;
  final ValueChanged<String> send;
  @override
  Widget build(BuildContext context) {
    final tv = d.couch;
    final nav = context.read<AppNavigation>();
    final data = nav.data;
    final id = data.contextBook;
    final w = tv
        ? 195.0
        : d.h < 700
        ? 78.0
        : d.mobile
        ? 105.0
        : d.split && !d.wide
        ? 168.0
        : d.h >= 900
        ? 141.0
        : 110.0;
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!d.short && id != null) ...[
          Jacket(id < 0 ? 0 : id, w),
          gap(d.h < 700 ? 14 : 25),
        ],
        text(
          title,
          tv
              ? 72
              : d.mobile
              ? 33
              : d.h < 700
              ? 38
              : d.wide
              ? 55
              : 46,
          book: true,
          align: TextAlign.center,
        ),
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Flexible(
              child: action(
                contextName,
                Icons.menu_book_outlined,
                scope,
                arrow: true,
                flat: true,
                tv: tv,
              ),
            ),
            if (!tv && id != null)
              circle('Clear context', Icons.close, clear, flat: true),
          ],
        ),
        if (tv) ...[
          gap(20),
          Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              action(
                'Ask about this book',
                Icons.graphic_eq,
                voice,
                primary: true,
                tv: true,
                first: true,
              ),
              gap(20),
              action('Type', Icons.keyboard_outlined, typeOnTv, tv: true),
              gap(20),
              action(
                'Use phone',
                Icons.phone_iphone,
                () => sheet(
                  context,
                  'Phone preview',
                  option(
                    context,
                    'Write a private note on phone',
                    Icons.edit_outlined,
                    () {
                      data.create();
                      nav.open(Scene.blank);
                    },
                  ),
                ),
                tv: true,
              ),
            ],
          ),
        ] else if (!d.mobile) ...[
          gap(d.h < 700 ? 12 : 27),
          composer,
        ],
        gap(
          tv
              ? 90
              : d.short
              ? 4
              : 16,
        ),
        Wrap(
          alignment: WrapAlignment.center,
          spacing: 10,
          children: [
            action(
              'Catch me up',
              Icons.history,
              () => send('Catch me up'),
              flat: true,
              tv: tv,
            ),
            action(
              tv ? question : 'Who’s who',
              Icons.people_outline,
              () => send(question),
              flat: true,
              tv: tv,
            ),
            if (tv)
              action(
                'My library',
                Icons.library_books_outlined,
                scope,
                tv: true,
              ),
          ],
        ),
      ],
    );
  }
}
