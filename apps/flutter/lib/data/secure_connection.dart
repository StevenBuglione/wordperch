import 'dart:io';

bool refusedSecurely(Object problem) => problem is TlsException;
