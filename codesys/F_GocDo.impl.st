IF ABS(fX) >= ABS(fY) THEN
    IF fX = 0 THEN
        F_GocDo := 0;
    ELSIF fX > 0 THEN
        F_GocDo := ATAN(fY / fX) * DO_RAD;
    ELSIF fY >= 0 THEN
        F_GocDo := ATAN(fY / fX) * DO_RAD + 180;
    ELSE
        F_GocDo := ATAN(fY / fX) * DO_RAD - 180;
    END_IF
ELSIF fY > 0 THEN
    F_GocDo := 90 - ATAN(fX / fY) * DO_RAD;
ELSE
    F_GocDo := -90 - ATAN(fX / fY) * DO_RAD;
END_IF
