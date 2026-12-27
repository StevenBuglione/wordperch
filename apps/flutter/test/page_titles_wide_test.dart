import 'package:flutter/widgets.dart';

import 'support/page_tops.dart';

void main() => checkPageTitles(
  const Size(1194, 834),
  only: const {
    'Home',
    'Library',
    'Highlights',
    'All highlights and notes',
    'A note',
    'A note’s practice',
    'All chats',
    'Settings',
    'Devices',
    'Your server',
    'Backups',
  },
);
