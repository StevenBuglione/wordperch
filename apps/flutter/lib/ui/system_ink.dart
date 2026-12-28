import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

abstract final class SystemInk {
  static SystemUiOverlayStyle of(Brightness clock, [Brightness? buttons]) =>
      (clock == Brightness.light
              ? SystemUiOverlayStyle.light
              : SystemUiOverlayStyle.dark)
          .copyWith(
            systemNavigationBarColor: const Color(0x00000000),
            systemNavigationBarContrastEnforced: false,
            systemNavigationBarIconBrightness: buttons ?? clock,
          );

  static void show(Brightness clock, Brightness buttons) =>
      SystemChrome.setSystemUIOverlayStyle(of(clock, buttons));

  static const _along = [.23, .5, .77];

  static List<Offset> buttonSpots(Size page, EdgeInsets safe) {
    if (safe.bottom <= 0 && safe.right > 0) {
      return [
        for (final part in _along)
          Offset(page.width - safe.right / 2, page.height * part),
      ];
    }
    return [
      for (final part in _along)
        Offset(page.width * part, page.height - safe.bottom / 2 - 1),
    ];
  }
}
