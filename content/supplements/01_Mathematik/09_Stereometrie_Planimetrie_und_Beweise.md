---
title: "09 Stereometrie, Planimetrie und Beweise"
subject: "Mathematik"
chapter: 9
tags:
  - passerelle2027
  - mathematik
  - stereometrie
  - planimetrie
  - rotationskoerper
  - aehnlichkeit
  - beweise
bm_gap: "hoch"
status: "offen"
estimated_hours: 16
---

# 09 Stereometrie, Planimetrie und Beweise

> [!tip] SMK-2023 Kontext und Einordnung
> **Warum dieses Vertiefungskapitel?** In der Berufsmaturität (BM) liegt der Schwerpunkt meist auf der rechnerischen Anwendung gegebener Formeln. Die **Passerelle (SMK-Richtlinien 2023)** verlangt darüber hinaus ein sicheres Beherrschen von **Körperzerlegungen, Rotationskörpern, Ähnlichkeitsargumentationen, Kreisgeometrie sowie das saubere Führen und mündliche Präsentieren mathematischer Beweise**. Gerade in der mündlichen Prüfung (15 Minuten Vorbereitung, 15 Minuten Prüfungsgespräch) sind klassische Herleitungen wie der Beweis von $\sqrt{2} \notin \mathbb{Q}$, der Satz von Pythagoras oder die Herleitung der Kegel-/Kugelvolumenformel über Cavalieri oder Integrale äusserst beliebt.

---

## Lernziele (SMK-Richtlinien)

- [ ] Ich kann Volumen, Mantel- und Oberfläche von Prismen, Pyramiden, Pyramidenstümpfen, Zylindern, Kegeln, Kegelstümpfen, Kugeln sowie Kugelsegmenten und Kugelsektoren sicher berechnen und herleiten.
- [ ] Ich kann zusammengesetzte Körper und ausgehöhlte Körper zerlegen sowie räumliche Strecken und Winkel mit Pythagoras und Trigonometrie in geeigneten Schnittfiguren bestimmen.
- [ ] Ich beherrsche das Prinzip von Cavalieri sowie die Berechnung von Rotationskörpern (um die $x$- und $y$-Achse, inklusive Hohlkörper zwischen zwei Kurven) mittels bestimmter Integrale.
- [ ] Ich wende Strahlensätze, Ähnlichkeitssätze, Zentrische Streckung und die Skalierungsgesetze ($k, k^2, k^3$) präzise auf geometrische Probleme an.
- [ ] Ich kann die zentralen Sätze der Kreisgeometrie (Thales, Zentri- und Peripheriewinkelsatz, Sehnenviereck, Tangentenviereck) sicher anwenden und begründen.
- [ ] Ich beherrsche die vier wichtigsten Beweismethoden (direkter Beweis, indirekter Beweis/Widerspruch, Kontraposition, vollständige Induktion) und kann Standardherleitungen strukturiert schriftlich und mündlich vortragen.

---

## 1. Stereometrie: Körper, Schnittebenen und Formelsystematik

In der Stereometrie unterscheidet man drei grundlegende Körperfamilien. Wer diese Systematik versteht, muss weniger auswendig lernen und erkennt sofort, wie sich die Volumen- und Oberflächenformeln auseinander ergeben.

### 1.1 Übersicht der Grundkörper

| Körper | Volumen $V$ | Mantelfläche $M$ | Oberfläche $O$ | Besonderheiten / Hilfsgrössen |
|---|---|---|---|---|
| **Prisma** (gerade) | $V = G \cdot h$ | $M = u_G \cdot h$ | $O = 2G + M$ | Querschnitt parallel zu $G$ stets kongruent |
| **Zylinder** (gerade) | $V = \pi r^2 h$ | $M = 2\pi r h$ | $O = 2\pi r (r + h)$ | Spezialfall des Prismas mit Kreisgrundfläche |
| **Pyramide** (gerade) | $V = \frac{1}{3} G \cdot h$ | Summe der Seitenflächen | $O = G + M$ | Regelmässig: $h_a^2 = h^2 + r_i^2$, $s^2 = h^2 + r_u^2$ |
| **Kreiskegel** (gerade) | $V = \frac{1}{3} \pi r^2 h$ | $M = \pi r s$ | $O = \pi r (r + s)$ | Mantellinie $s = \sqrt{r^2 + h^2}$, Öffnungswinkel $\alpha$ |
| **Pyramidenstumpf** | $V = \frac{h}{3}\!\left(G_1 + \sqrt{G_1 G_2} + G_2\right)$ | Summe der Trapeze | $O = G_1 + G_2 + M$ | Ähnliche Deck- und Grundfläche: $\frac{G_2}{G_1} = k^2$ |
| **Kegelstumpf** | $V = \frac{\pi h}{3}\!\left(R^2 + Rr + r^2\right)$ | $M = \pi s (R + r)$ | $O = \pi\!\left(R^2 + r^2 + s(R+r)\right)$ | Mantellinie $s = \sqrt{h^2 + (R - r)^2}$ |
| **Kugel** | $V = \frac{4}{3} \pi r^3$ | — | $O = 4\pi r^2$ | Beachte: $O = \frac{\mathrm{d}V}{\mathrm{d}r}$ |
| **Kugelsegment** (Kappe) | $V = \frac{\pi h^2}{3}(3r - h)$ | $M_{\text{Kappe}} = 2\pi r h$ | $O = M_{\text{Kappe}} + \pi a^2$ | Schnittradius $a = \sqrt{h(2r - h)}$ |
| **Kugelsektor** (Kugelausschnitt) | $V = \frac{2}{3} \pi r^2 h$ | $M_{\text{Kappe}} = 2\pi r h$ | $O = \pi r (2h + a)$ | Kappe + Kegel mit Höhe $r - h$ |

> [!info] Die $\frac{1}{3}$-Regel und der Zusammenhang von Kugelvolumen und Oberfläche
> Alle **spitz zulaufenden Körper** (Pyramide, Kegel) besitzen genau $\frac{1}{3}$ des Volumens des umhüllenden Prismas beziehungsweise Zylinders mit gleicher Grundfläche $G$ und gleicher Höhe $h$.
>
> Bei der **Kugel** lässt sich das Volumen anschaulich als Summe unendlich vieler dünner Pyramiden mit Spitze im Kugelmittelpunkt und Grundflächen $\Delta A_i$ auf der Kugeloberfläche deuten. Jede Pyramide hat die Höhe $r$:
> $$V = \sum \frac{1}{3} \Delta A_i \cdot r = \frac{1}{3} r \cdot O = \frac{1}{3} r \cdot 4\pi r^2 = \frac{4}{3}\pi r^3$$
> Umgekehrt gilt durch Ableiten nach dem Radius: $\frac{\mathrm{d}V}{\mathrm{d}r} = 4\pi r^2 = O$ — ein kleiner Zuwachs $\mathrm{d}r$ legt eine dünne Schale der Dicke $\mathrm{d}r$ und Fläche $O$ um die Kugel.

### 1.2 Strategische Zerlegung räumlicher Aufgaben

Viele Prüfungsaufgaben in der Stereometrie verlangen nicht das blinde Einsetzen in eine Stumpfformel, sondern das Identifizieren des **richtigen ebenen Schnittes** (Stützdreieck oder Trapez).

```mermaid
flowchart TD
    S["Räumliche Geometrieaufgabe"] --> Q1{"Ist der Körper gerade oder schief?"}
    Q1 -->|"schief"| C["Cavalieri prüfen: nur Höhe senkrecht zu G zählt für V!"]
    Q1 -->|"gerade"| Q2{"Körperstumpf oder zusammengesetzt?"}
    Q2 -->|"Stumpf"| E["Zu ganzer Spitze ergänzen und Strahlensatz anwenden"]
    Q2 -->|"Zusammengesetzt"| Z["In Grundkörper zerlegen (Addieren/Subtrahieren)"]
    E --> D["Massgebende Schnittfigur herauszeichnen (2D)"]
    Z --> D
    C --> D
    D --> T["Pythagoras, Trigonometrie oder Ähnlichkeit anwenden"]
```

### 1.3 Abwicklung des Kegels (Kreissektor-Beziehung)

Ein häufiger Stolperstein ist das Aufrollen eines Kegelmantels in die Ebene. Der Mantel eines geraden Kreiskegels mit Grundkreisradius $r$ und Mantellinie $s$ bildet einen **Kreissektor** mit Sektorradius $s$ und Mittelpunktswinkel $\varphi$ (in Grad) beziehungsweise $\varphi_{\text{rad}}$ (im Bogenmass).

Da die Bogenlänge des Sektors genau dem Umfang des Grundkreises entspricht, gilt:
$$2\pi r = \frac{\varphi}{360^\circ} \cdot 2\pi s \quad \Longleftrightarrow \quad \frac{r}{s} = \frac{\varphi}{360^\circ} \quad \Longleftrightarrow \quad \varphi_{\text{rad}} = \frac{2\pi r}{s}$$

Für die Mantelfläche folgt daraus unmittelbar:
$$M = \frac{\varphi_{\text{rad}}}{2} s^2 = \frac{2\pi r}{2s} s^2 = \pi r s$$

> [!warning] Prüfungsfalle: Mantellinie $s$ vs. Körperhöhe $h$ und schiefe Körper
> 1. Bei der Berechnung der Kegelmantelfläche $M = \pi r s$ darf **niemals** die Höhe $h$ anstelle der Mantellinie $s$ eingesetzt werden. In einer regelmässigen quadratischen Pyramide ist die Höhe einer Seitendreiecksfläche $h_a$ verschieden von sowohl $h$ als auch der Seitenkante $s$!
> 2. Bei **schiefen** Prismen, Zylindern, Pyramiden und Kegeln bleibt die **Volumenformel** (mit senkrechter Höhe $h$) gemäss dem Prinzip von Cavalieri exakt gültig — die **Mantelflächenformel** $M = \pi r s$ hingegen **nicht**!

### 1.4 Das Prinzip von Cavalieri

> [!info] Satz von Cavalieri
> Zwei Körper $K_1$ und $K_2$ gleicher Höhe $h$ haben dasselbe Volumen, wenn ihre Schnittflächen $A_1(z)$ und $A_2(z)$ mit jeder zu einer festen Grundebene parallelen Ebene in jeder Höhe $z \in [0, h]$ denselben Flächeninhalt besitzen:
> $$\forall z \in [0, h]: \; A_1(z) = A_2(z) \implies V(K_1) = V(K_2)$$

**Klassische Anwendung — Herleitung des Kugelvolumens (Antikörper-Beweis):**
Betrachte eine Halbkugel vom Radius $R$ und daneben einen geraden Kreiszylinder mit Radius $R$ und Höhe $R$, aus dem ein auf der Spitze stehender Kegel (Radius $R$, Höhe $R$) ausgebohrt wurde. Auf der Höhe $z$ über der Grundebene ($0 \le z \le R$):
- **Halbkugel:** Die Schnittfläche ist ein Kreis mit Radius $\rho(z) = \sqrt{R^2 - z^2}$, also:
  $$A_{\text{Halbkugel}}(z) = \pi (R^2 - z^2)$$
- **Zylinder minus Kegel (Antikörper):** Die Schnittfläche ist ein Kreisring mit Aussenradius $R$ und Innenradius $z$ (wegen $\frac{r_{\text{Kegel}}}{z} = \frac{R}{R} = 1$), also:
  $$A_{\text{Ring}}(z) = \pi R^2 - \pi z^2 = \pi (R^2 - z^2)$$

Da beide Schnittflächen in jeder Höhe $z$ exakt übereinstimmen, folgt nach Cavalieri:
$$V_{\text{Halbkugel}} = V_{\text{Zylinder}} - V_{\text{Kegel}} = \pi R^3 - \frac{1}{3}\pi R^3 = \frac{2}{3}\pi R^3 \implies V_{\text{Kugel}} = \frac{4}{3}\pi R^3$$

> [!example] Musterbeispiel 1: Raumdiagonale, Neigungswinkel und Pyramidenstumpf
> **Aufgabe:** Eine gerade quadratische Pyramide hat die Grundkante $a = 12\,\text{cm}$ und die Höhe $h = 8\,\text{cm}$.
> (a) Berechne den Neigungswinkel $\alpha$ einer Seitenfläche und den Winkel $\beta$ einer Seitenkante gegenüber der Grundfläche.
> (b) In welcher Höhe $h_0$ über der Grundfläche muss ein Parallelschnitt gelegt werden, damit die obere Restpyramide genau halb so viel Volumen hat wie der gesamte Körper?
>
> **Lösung:**
> (a) **Stützdreiecke bestimmen:**
> - Für $\alpha$ (Seitenfläche): Der Fuss der Seitenhöhe $h_a$ halbiert die Grundkante, der Abstand zum Mittelpunkt ist $r_i = \frac{a}{2} = 6\,\text{cm}$.
>   $$\tan\alpha = \frac{h}{a/2} = \frac{8}{6} = \frac{4}{3} \implies \alpha = \arctan\!\left(\frac{4}{3}\right) \approx 53.13^\circ$$
> - Für $\beta$ (Seitenkante): Der Abstand einer Ecke zum Mittelpunkt ist die halbe Grundflächendiagonale $r_u = \frac{a\sqrt{2}}{2} = 6\sqrt{2}\,\text{cm}$.
>   $$\tan\beta = \frac{h}{r_u} = \frac{8}{6\sqrt{2}} = \frac{2\sqrt{2}}{3} \approx 0.9428 \implies \beta \approx 43.31^\circ$$
> *(Kontrolle: $\beta < \alpha$ ist immer plausibel, weil die Seitenkante weiter aussen liegt als die Seitenflächenmitte!)*
>
> (b) **Skalierung für die Halbierung des Volumens:**
> Die obere Pyramide ist ähnlich zur ganzen Pyramide mit dem Ähnlichkeitsfaktor $k = \frac{h_{\text{oben}}}{h}$. Für das Volumen gilt:
> $$k^3 = \frac{V_{\text{oben}}}{V_{\text{ges}}} = \frac{1}{2} \implies k = \frac{1}{\sqrt[3]{2}} \approx 0.7937$$
> Die Höhe der oberen Pyramide ist somit $h_{\text{oben}} = k \cdot h \approx 6.35\,\text{cm}$.
> Gesucht ist die Höhe **über der Grundfläche**:
> $$h_0 = h - h_{\text{oben}} = 8\,\text{cm} \cdot \left(1 - \frac{1}{\sqrt[3]{2}}\right) \approx 1.65\,\text{cm}$$

---

## 2. Rotationskörper (Integralgeometrie)

Wenn der Graph einer stetigen Funktion $f$ auf einem Intervall $[a, b]$ um eine Koordinatenachse rotiert, entsteht ein Rotationskörper. Das Volumen ergibt sich als Grenzwert unendlich vieler dünner Zylinderscheiben (Scheibenmethode).

### 2.1 Die Grundformeln der Rotation

| Achse | Rotierender Bereich | Volumenformel |
|---|---|---|
| **$x$-Achse** | Fläche zwischen $y = f(x)$ und der $x$-Achse auf $[a, b]$ | $$V_x = \pi \int_a^b \big(f(x)\big)^2\,\mathrm{d}x$$ |
| **$x$-Achse (Hohlkörper)** | Fläche zwischen $y = f(x)$ (aussen) und $y = g(x)$ (innen) mit $\lvert f(x)\rvert \ge \lvert g(x)\rvert$ | $$V_x = \pi \int_a^b \Big(\big(f(x)\big)^2 - \big(g(x)\big)^2\Big)\,\mathrm{d}x$$ |
| **$y$-Achse** | Umkehrbare Funktion $y = f(x) \iff x = f^{-1}(y)$ für $y \in [c, d]$ | $$V_y = \pi \int_c^d \big(f^{-1}(y)\big)^2\,\mathrm{d}y$$ |
| **$y$-Achse (Schalenmethode)** | Nicht leicht umkehrbar: $x \in [a, b]$ mit $0 \le a < b$ und $f(x) \ge 0$ | $$V_y = 2\pi \int_a^b x \cdot f(x)\,\mathrm{d}x$$ |

> [!warning] Häufigster Fehler bei Rotationshohlkörpern!
> Beim Volumen zwischen zwei Kurven $f$ und $g$ (mit $|f(x)| \ge |g(x)| \ge 0$) muss **zuerst quadriert und dann subtrahiert** werden:
> $$\pi \int_a^b \Big(f(x)^2 - g(x)^2\Big)\,\mathrm{d}x \quad \neq \quad \pi \int_a^b \big(f(x) - g(x)\big)^2\,\mathrm{d}x$$
> Geometrischer Grund: Die Schnittfläche ist ein **Kreisring** $\pi R^2 - \pi r^2$, kein Vollkreis mit Radius $R - r$!
> Ebenso darf beim Rotieren um die $x$-Achse der Faktor $\pi$ vor dem Integral nicht vergessen werden.

> [!example] Musterbeispiel 2: Herleitung der Kegel- und Kugelvolumenformel durch Rotation
> **Aufgabe:** Leite die Volumenformel eines geraden Kreiskegels (Radius $r$, Höhe $h$) und einer Kugel (Radius $R$) über ein Rotationsintegral her.
>
> **Lösung:**
> 1. **Kegel:** Die Strecke vom Ursprung $(0 \mid 0)$ zum Punkt $(h \mid r)$ liegt auf der Ursprungsgeraden $f(x) = \frac{r}{h} x$. Rotation um die $x$-Achse über $[0, h]$:
>    $$V_{\text{Kegel}} = \pi \int_0^h \left(\frac{r}{h} x\right)^2 \mathrm{d}x = \pi \frac{r^2}{h^2} \left[\frac{x^3}{3}\right]_0^h = \pi \frac{r^2}{h^2} \cdot \frac{h^3}{3} = \frac{1}{3}\pi r^2 h$$
> 2. **Kugel:** Der obere Halbkreis um den Ursprung hat die Gleichung $x^2 + y^2 = R^2 \implies f(x) = \sqrt{R^2 - x^2}$ für $x \in [-R, R]$. Wegen Achsensymmetrie genügt das doppelte Integral über $[0, R]$:
>    $$V_{\text{Kugel}} = 2\pi \int_0^R \left(\sqrt{R^2 - x^2}\right)^2 \mathrm{d}x = 2\pi \int_0^R (R^2 - x^2)\,\mathrm{d}x = 2\pi \left[R^2 x - \frac{x^3}{3}\right]_0^R = 2\pi \left(R^3 - \frac{R^3}{3}\right) = \frac{4}{3}\pi R^3$$

### 2.2 Rotation um verschobene Achsen

Rotiert der Graph von $f(x)$ nicht um $y = 0$, sondern um die waagrechte Gerade $y = y_0$, verändert sich der lokale Radius der Zylinderscheibe zu $R(x) = |f(x) - y_0|$. Das Volumen beträgt dann:
$$V = \pi \int_a^b \big(f(x) - y_0\big)^2\,\mathrm{d}x$$
*(Man verschiebt das Problem gedanklich um $-y_0$ in Richtung $y$-Achse, bis die Rotationsachse auf der $x$-Achse liegt.)*

---

## 3. Planimetrie: Strahlensätze, Ähnlichkeit und Kreisgeometrie

### 3.1 Strahlensätze (V-Figur und X-Figur)

Zwei von einem Zentrum $Z$ ausgehende Strahlen (bzw. sich in $Z$ schneidende Geraden) werden von **zwei parallelen Geraden** geschnitten. Auf dem ersten Strahl entstehen die Punkte $A, A'$ (mit $ZA, ZA'$) und auf dem zweiten die Punkte $B, B'$ (mit $ZB, ZB'$).

| Satz | Aussage (V- und X-Figur) | Merksatz |
|---|---|---|
| **1. Strahlensatz** | $\dfrac{ZA}{ZA'} = \dfrac{ZB}{ZB'}$ bzw. $\dfrac{ZA}{AA'} = \dfrac{ZB}{BB'}$ | Abschnitte auf dem 1. Strahl verhalten sich wie entsprechende Abschnitte auf dem 2. Strahl. |
| **2. Strahlensatz** | $\dfrac{AB}{A'B'} = \dfrac{ZA}{ZA'} = \dfrac{ZB}{ZB'}$ | Parallelen verhalten sich wie die zugehörigen Abstände **ab dem Zentrum $Z$**! |
| **Umkehrung 1. Satz** | Gilt $\frac{ZA}{ZA'} = \frac{ZB}{ZB'}$, so folgt $AB \parallel A'B'$. | Die Umkehrung gilt nur für den 1. Strahlensatz (nicht allgemein für den 2.!). |

> [!warning] Prüfungsfalle beim 2. Strahlensatz!
> Beim zweiten Strahlensatz steht im Nenner **immer die Gesamtstrecke ab dem Zentrum $Z$**, niemals der Zwischenabschnitt $AA'$:
> $$\frac{AB}{A'B'} = \frac{ZA}{ZA'} \quad \text{aber} \quad \frac{AB}{A'B'} \neq \frac{ZA}{AA'}$$

### 3.2 Ähnlichkeit und zentrische Streckung

Zwei Figuren $F$ und $F'$ heissen **ähnlich** ($F \sim F'$), wenn sie durch eine Ähnlichkeitsabbildung (Kongruenzabbildung kombiniert mit zentrischer Streckung vom Streckfaktor $k > 0$) aufeinander abgebildet werden können.

**Ähnlichkeitssätze für Dreiecke:**
1. **WW (Winkel-Winkel):** Stimmen zwei Dreiecke in zwei (und damit allen drei) Innenwinkeln überein, sind sie ähnlich. *(Mit Abstand der wichtigste Satz in Beweisaufgaben!)*
2. **S:S:S:** Alle drei Seitenpaare stehen im gleichen Verhältnis $k$.
3. **S:W:S:** Zwei Seitenpaare stehen im gleichen Verhältnis und der eingeschlossene Winkel ist gleich gross.
4. **S:s:W:** Zwei Seitenpaare stehen im gleichen Verhältnis und der der grösseren Seite gegenüberliegende Winkel ist gleich gross.

**Skalierungsgesetze (für alle ähnlichen ebenen und räumlichen Figuren):**
- **Längen** (Seiten, Höhen, Umfänge, Diagonalen, Radien): $L' = k \cdot L$
- **Flächen** (Grund-, Mantel-, Oberflächen): $A' = k^2 \cdot A$
- **Volumina** (und bei gleicher Dichte auch **Massen**!): $V' = k^3 \cdot V$

### 3.3 Kreisgeometrie

| Satz | Aussage | Wichtige Folgerung / Anwendung |
|---|---|---|
| **Zentri-Peripheriewinkelsatz** | Über derselben Sehne $AB$ (bzw. demselben Bogen) ist der Mittelpunktswinkel (Zentriwinkel $\mu = \angle AMB$) stets doppelt so gross wie der Umfangswinkel (Peripheriewinkel $\varphi = \angle ACB$): $\mu = 2\varphi$. | Alle Peripheriewinkel auf derselben Seite der Sehne $AB$ sind gleich gross (Fasskreisbogen). |
| **Satz des Thales** | Liegt $C$ auf dem Kreis über dem Durchmesser $AB$, so ist $\angle ACB = 90^\circ$. | Spezialfall des Zentriwinkelsatzes mit $\mu = 180^\circ \implies \varphi = 90^\circ$. |
| **Sehnen-Tangentenwinkel** | Der Winkel zwischen der Sehne $AB$ und der Kreistangente in $A$ ist gleich dem Peripheriewinkel über $AB$ auf der Gegenseite. | Hilfsmittel für Ähnlichkeitsbeweise mit Tangenten. |
| **Sehnenviereck** | Ein Viereck hat genau dann einen Umkreis, wenn sich gegenüberliegende Winkel zu $180^\circ$ ergänzen: $\alpha + \gamma = \beta + \delta = 180^\circ$. | Begründung, dass vier Punkte auf einem Kreis liegen. |
| **Tangentenviereck** | Ein konvexes Viereck hat genau dann einen Inkreis, wenn die Summen gegenüberliegender Seiten gleich sind: $a + c = b + d$. | Tangentenabschnitte von einem äusseren Punkt zum Kreis sind gleich lang. |
| **Sekanten-/Sehnensatz** | Schneiden sich zwei Sehnen $AB$ und $CD$ im Punkt $S$, so gilt: $\overline{AS} \cdot \overline{BS} = \overline{CS} \cdot \overline{DS}$. | Folgt direkt aus Ähnlichkeit $\triangle ACS \sim \triangle DBS$ (WW). |

> [!example] Musterbeispiel 3: Beweis des Sehnensatzes über Ähnlichkeit
> **Behauptung:** Schneiden sich zwei Sehnen $AB$ und $CD$ eines Kreises im inneren Punkt $S$, so gilt $\overline{AS} \cdot \overline{BS} = \overline{CS} \cdot \overline{DS}$.
>
> **Beweis:**
> 1. Zeichne die Hilfssehnen $AC$ und $DB$. Es entstehen die Dreiecke $\triangle ACS$ und $\triangle DBS$.
> 2. **Winkelvergleich:**
>    - $\angle ASC = \angle DSB$ (Scheitelwinkel).
>    - $\angle CAS = \angle CAB = \angle CDB = \angle SDB$ (Peripheriewinkel über demselben Kreisbogen $\widehat{CB}$).
> 3. Nach dem Ähnlichkeitssatz **WW** gilt $\triangle ACS \sim \triangle DBS$.
> 4. Das Verhältnis entsprechender Seiten (gegenüber gleichen Winkeln) ist konstant:
>    $$\frac{\overline{AS}}{\overline{DS}} = \frac{\overline{CS}}{\overline{BS}}$$
> 5. Über Kreuz multiplizieren liefert die Behauptung:
>    $$\overline{AS} \cdot \overline{BS} = \overline{CS} \cdot \overline{DS} \qquad \square$$

---

## 4. Mathematische Beweismethoden und mündliche Herleitungen

In der Passerelle prüft die SMK nicht nur Ergebnisse, sondern **mathematische Argumentationsfähigkeit**. Jeder formale Beweis besteht aus einer klaren Struktur: **Voraussetzung $\to$ Behauptung $\to$ Beweisschritte mit Begründung $\to$ Abschluss ($\square$ oder q.e.d.)**.

### 4.1 Die vier zentralen Beweismethoden im Überblick

| Methode | Logische Struktur | Wann einsetzen? | Klassische Prüfungsbeispiele |
|---|---|---|---|
| **Direkter Beweis** | $A \implies A_1 \implies \dots \implies B$ | Aussage lässt sich algebraisch oder geometrisch direkt umformen. | Summe dreier aufeinanderfolgender ganzer Zahlen ist durch 3 teilbar; Satz des Thales; Höhensatz. |
| **Kontraposition** | $\neg B \implies \neg A$ (logisch äquivalent zu $A \implies B$) | Wenn die Negation der Behauptung handlicher ist als die Voraussetzung. | «Wenn $n^2$ gerade ist, dann ist $n$ gerade.» (Gegenteil: $n$ ungerade $\implies n^2$ ungerade). |
| **Indirekter Beweis** (Widerspruch) | Annahme $A \land \neg B \implies$ Widerspruch ($W$) | Existenz-/Unmöglichkeitsaussagen, Irrationalität, Unendlichkeit. | $\sqrt{2} \notin \mathbb{Q}$; Es gibt unendlich viele Primzahlen (Euklid). |
| **Vollständige Induktion** | 1. **IA:** $P(n_0)$ wahr. 2. **IS:** $P(n) \implies P(n+1)$ | Aussagen über alle natürlichen Zahlen $n \ge n_0$ (Summen, Teilbarkeit, Ungleichungen). | Gausssche Summenformel; Geometrische Summe; Bernoulli-Ungleichung. |

```mermaid
flowchart TD
    B["Aussage beweisen: Für alle x gilt A => B"] --> Q1{"Aussage über alle natürlichen Zahlen n >= n0?"}
    Q1 -->|"Ja (Summen, Reihen, Teilbarkeit)"| IND["Vollständige Induktion (IA, IV, IS)"]
    Q1 -->|"Nein"| Q2{"Geht es um Nicht-Existenz, Irrationalität oder Unendlichkeit?"}
    Q2 -->|"Ja"| WID["Indirekter Beweis (Widerspruch: A und nicht B)"]
    Q2 -->|"Nein"| Q3{"Ist 'nicht B' einfacher zu handhaben als A?"}
    Q3 -->|"Ja"| KON["Kontraposition (nicht B => nicht A)"]
    Q3 -->|"Nein"| DIR["Direkter Beweis (A => ... => B)"]
```

### 4.2 Vier Pflicht-Herleitungen für die mündliche Prüfung

Die folgenden vier Beweise solltest du frei an einer Tafel oder auf einem Blatt Papier in jeweils 3–4 Minuten erklären können.

#### Herleitung A: Irrationalität von $\sqrt{2}$ (Indirekter Beweis)
- **Behauptung:** $\sqrt{2}$ ist keine rationale Zahl ($\sqrt{2} \notin \mathbb{Q}$).
- **Annahme (Gegenteil):** Es gibt teilerfremde Zahlen $p, q \in \mathbb{N}$ ($\operatorname{ggT}(p, q) = 1$) mit $\sqrt{2} = \frac{p}{q}$.
- **Umformung:** Quadrieren ergibt $2 = \frac{p^2}{q^2} \iff p^2 = 2q^2$.
- **Schluss 1:** Da $p^2$ ein Vielfaches von $2$ ist, ist $p^2$ gerade. Nach der Kontraposition («ungerade $\cdot$ ungerade = ungerade») muss auch **$p$ gerade** sein.
- **Einsetzen:** Schreibe $p = 2k$ ($k \in \mathbb{N}$). Dann gilt $(2k)^2 = 2q^2 \iff 4k^2 = 2q^2 \iff q^2 = 2k^2$.
- **Schluss 2:** Folglich ist auch $q^2$ und damit **$q$ gerade**.
- **Widerspruch:** Sowohl $p$ als auch $q$ sind durch $2$ teilbar, im Widerspruch zur Voraussetzung $\operatorname{ggT}(p, q) = 1$. Also ist die Annahme falsch und $\sqrt{2} \notin \mathbb{Q}$. $\square$

#### Herleitung B: Es gibt unendlich viele Primzahlen (Satz von Euklid)
- **Annahme:** Es existieren nur endlich viele Primzahlen $p_1, p_2, \dots, p_n$.
- **Konstruktion:** Bilde die Zahl $N = p_1 \cdot p_2 \cdots p_n + 1$.
- **Analyse:** $N$ ist grösser als $1$, besitzt also mindestens einen Primteiler $p$ (Fundamentalsatz der Arithmetik). Teilt man $N$ durch irgendeine der angenommenen Primzahlen $p_i$, bleibt stets der **Rest $1$** übrig.
- **Widerspruch:** Keine der Zahlen $p_1, \dots, p_n$ teilt $N$. Somit existiert eine neue Primzahl $p \notin \{p_1, \dots, p_n\}$. Die Annahme war falsch; es gibt unendlich viele Primzahlen. $\square$

*(Wichtige mündliche Nachfrage: Ist $N$ selbst immer prim? **Nein!** Gegenbeispiel: $2 \cdot 3 \cdot 5 \cdot 7 \cdot 11 \cdot 13 + 1 = 30031 = 59 \cdot 509$. Nur ein **Primteiler** von $N$ muss neu sein!)*

#### Herleitung C: Satz des Pythagoras (Flächenbeweis)
Zeichne ein grosses Quadrat mit Seitenlänge $a + b$ und platziere vier kongruente rechtwinklige Dreiecke (Katheten $a, b$, Hypotenuse $c$) in die vier Ecken.
- Die innere Lücke ist ein Viereck mit vier Seiten der Länge $c$. Da an jeder Ecke die Winkel $\alpha + \beta = 90^\circ$ einen gestreckten Winkel $180^\circ$ ergänzen, beträgt jeder Innenwinkel des inneren Vierecks $90^\circ$ — es ist ein **Quadrat der Fläche $c^2$**.
- Flächenvergleich (Gesamtfläche = 4 Dreiecke + inneres Quadrat):
  $$(a + b)^2 = 4 \cdot \frac{1}{2} ab + c^2 \iff a^2 + 2ab + b^2 = 2ab + c^2 \iff a^2 + b^2 = c^2 \qquad \square$$

#### Herleitung D: Vollständige Induktion (Gausssche Summenformel)
**Behauptung:** Für alle $n \in \mathbb{N}$ gilt $\sum_{k=1}^{n} k = \frac{n(n+1)}{2}$.
1. **Induktionsanfang (IA, $n = 1$):** Linke Seite $= 1$; Rechte Seite $= \frac{1 \cdot 2}{2} = 1$. Stimmt!
2. **Induktionsvoraussetzung (IV):** Für ein festes, beliebiges $n \in \mathbb{N}$ gelte $\sum_{k=1}^{n} k = \frac{n(n+1)}{2}$.
3. **Induktionsschritt (IS, $n \to n+1$):**
   $$\sum_{k=1}^{n+1} k = \left(\sum_{k=1}^{n} k\right) + (n+1) \stackrel{\text{IV}}{=} \frac{n(n+1)}{2} + (n+1) = (n+1)\left(\frac{n}{2} + 1\right) = \frac{(n+1)(n+2)}{2}$$
   Das entspricht exakt der Zielformel für $n+1$. Damit gilt die Formel für alle $n \in \mathbb{N}$. $\square$

> [!warning] Prüfungsfalle bei der vollständigen Induktion!
> Niemals das zu beweisende Ergebnis für $n+1$ hinschreiben und «beide Seiten umformen, bis etwas Wahres steht» (Zirkelschluss-Gefahr!). Immer strikt bei der **linken Seite** für $n+1$ beginnen, die **IV sauber zitieren** und schrittweise zur rechten Seite umformen. Ebenso muss man für Teilbarkeitsbeweise beim IS ein Vielfaches eindeutig herausziehen (z.B. $3 \cdot (\text{ganze Zahl})$).

> [!example] Musterbeispiel 4: Teilbarkeitsbeweis mit vollständiger Induktion
> **Aufgabe:** Beweise, dass $n^3 - n$ für alle $n \in \mathbb{N}$ durch $6$ teilbar ist.
>
> **Lösung (via Induktion):**
> 1. **IA ($n = 1$):** $1^3 - 1 = 0 = 6 \cdot 0$, durch $6$ teilbar.
> 2. **IV:** Für ein $n \in \mathbb{N}$ ist $n^3 - n$ durch $6$ teilbar (d.h. $n^3 - n = 6m$ mit $m \in \mathbb{Z}$).
> 3. **IS ($n \to n+1$):**
>    $$(n+1)^3 - (n+1) = (n^3 + 3n^2 + 3n + 1) - n - 1 = (n^3 - n) + 3n(n+1)$$
>    - Der erste Term $n^3 - n$ ist nach IV durch $6$ teilbar.
>    - Im zweiten Term $3n(n+1)$ sind $n$ und $n+1$ zwei aufeinanderfolgende ganze Zahlen, also ist eine von ihnen gerade (durch $2$ teilbar). Damit ist $n(n+1) = 2k$ und $3n(n+1) = 6k$ ebenfalls durch $6$ teilbar!
>    - Die Summe zweier Vielfacher von $6$ ist wieder durch $6$ teilbar: $6m + 6k = 6(m+k)$. $\square$
> *(Eleganter direkter Kurzbeweis zur Kontrolle: $n^3 - n = (n-1)n(n+1)$ ist das Produkt dreier aufeinanderfolgender ganzer Zahlen. Eine davon ist durch $3$ teilbar, mindestens eine durch $2$, also ist das Produkt stets durch $2 \cdot 3 = 6$ teilbar!)*

---

## Übungsaufgaben

Die Aufgaben steigern sich systematisch von **Leicht (1–4)** über **Mittel (5–9)** bis hin zu **Prüfungsniveau (10–14)**.

> [!question] Aufgabe 1 (Leicht – Abwicklung eines Kreiskegels)
> Ein Kreissektor mit Radius $s = 15\,\text{cm}$ und Mittelpunktswinkel $\varphi = 216^\circ$ wird zu einem geraden Kreiskegel zusammengeklebt. Berechne Grundkreisradius $r$, Höhe $h$, Volumen $V$ und Oberfläche $O$ des Kegels.

> [!success]- Lösung anzeigen
> - **Grundkreisradius:** Aus $\frac{r}{s} = \frac{\varphi}{360^\circ}$ folgt:
>   $$r = 15 \cdot \frac{216}{360} = 15 \cdot \frac{3}{5} = 9\,\text{cm}$$
> - **Höhe:** $h = \sqrt{s^2 - r^2} = \sqrt{225 - 81} = \sqrt{144} = 12\,\text{cm}$ (pythagoreisches Tripel $9, 12, 15$).
> - **Volumen:** $V = \frac{1}{3}\pi r^2 h = \frac{1}{3}\pi \cdot 81 \cdot 12 = 324\pi \approx 1017.88\,\text{cm}^3$.
> - **Oberfläche:** $O = \pi r(r + s) = \pi \cdot 9 \cdot (9 + 15) = 216\pi \approx 678.58\,\text{cm}^2$.

> [!question] Aufgabe 2 (Leicht – Ähnlichkeit und Skalierung)
> Ein massives Bronze-Denkmal ist $2.4\,\text{m}$ hoch und wiegt $810\,\text{kg}$. Ein exakt ähnliches Modell aus derselben Bronze soll $40\,\text{cm}$ hoch sein. Wie schwer wird das Modell, und wie verhalten sich die benötigten Farbflächen für einen Anstrich?

> [!success]- Lösung anzeigen
> - **Ähnlichkeitsfaktor:** $k = \frac{0.4\,\text{m}}{2.4\,\text{m}} = \frac{1}{6}$.
> - **Masse (proportional zum Volumen, also $k^3$):**
>   $$m_{\text{Modell}} = k^3 \cdot m_{\text{Original}} = \left(\frac{1}{6}\right)^3 \cdot 810\,\text{kg} = \frac{810}{216}\,\text{kg} = 3.75\,\text{kg}$$
> - **Farbfläche (proportional zur Oberfläche, also $k^2$):**
>   $$\frac{A_{\text{Modell}}}{A_{\text{Original}}} = \left(\frac{1}{6}\right)^2 = \frac{1}{36}$$
>   Das Modell benötigt genau $\frac{1}{36}$ (ca. $2.78\,\%$) der Farbmenge des Originals.

> [!question] Aufgabe 3 (Leicht – Strahlensätze in der V-Figur)
> Gegeben ist eine V-Figur mit Zentrum $Z$ und Parallelen $AB \parallel A'B'$. Es gilt $\overline{ZA} = 4\,\text{cm}$, $\overline{AA'} = 6\,\text{cm}$ und $\overline{AB} = 5\,\text{cm}$. Berechne $\overline{A'B'}$ und (falls $\overline{ZB} = 6\,\text{cm}$) die Strecke $\overline{BB'}$.

> [!success]- Lösung anzeigen
> - Zuerst die Gesamtstrecke ab $Z$ bestimmen: $\overline{ZA'} = \overline{ZA} + \overline{AA'} = 4 + 6 = 10\,\text{cm}$.
> - **2. Strahlensatz:**
>   $$\frac{\overline{A'B'}}{\overline{AB}} = \frac{\overline{ZA'}}{\overline{ZA}} \implies \overline{A'B'} = 5 \cdot \frac{10}{4} = 12.5\,\text{cm}$$
> - **1. Strahlensatz:**
>   $$\frac{\overline{BB'}}{\overline{ZB}} = \frac{\overline{AA'}}{\overline{ZA}} \implies \overline{BB'} = 6 \cdot \frac{6}{4} = 9\,\text{cm}$$

> [!question] Aufgabe 4 (Leicht – Kreisgeometrie: Zentri- und Peripheriewinkel)
> Die Punkte $A, B, C$ liegen auf einem Kreis mit Mittelpunkt $M$. Der Winkel $\angle AMB$ (gegenüber $C$) misst $118^\circ$. Auf der Seite von $C$ liegt ein weiterer Punkt $D$ auf dem Kreis, auf der gegenüberliegenden Seite der Sehne $AB$ ein Punkt $E$. Bestimme die Winkel $\angle ACB$, $\angle ADB$ und $\angle AEB$.

> [!success]- Lösung anzeigen
> - Nach dem **Zentri-Peripheriewinkelsatz** gilt:
>   $$\angle ACB = \frac{1}{2} \angle AMB = \frac{118^\circ}{2} = 59^\circ$$
> - $D$ liegt auf demselben Bogen wie $C$ (gleiche Seite von $AB$), also ebenfalls $\angle ADB = 59^\circ$.
> - $ACBE$ bildet ein **Sehnenviereck**, in dem sich gegenüberliegende Winkel zu $180^\circ$ ergänzen:
>   $$\angle AEB = 180^\circ - \angle ACB = 180^\circ - 59^\circ = 121^\circ$$

> [!question] Aufgabe 5 (Mittel – Kugelvolumen und Kugelsegment)
> Eine Holzkugel mit Radius $R = 10\,\text{cm}$ wird so angeschnitten, dass die kreisförmige Schnittfläche einen Radius von $a = 6\,\text{cm}$ hat. Berechne die Höhe $h$ der kleineren abgeschnittenen Kugelkappe sowie ihr Volumen $V_{\text{Kappe}}$ und die gekrümmte Kappenfläche $M_{\text{Kappe}}$.

> [!success]- Lösung anzeigen
> - Abstand des Schnittes vom Kugelmittelpunkt mit Pythagoras:
>   $$d = \sqrt{R^2 - a^2} = \sqrt{100 - 36} = \sqrt{64} = 8\,\text{cm}$$
> - Höhe der kleineren Kugelkappe: $h = R - d = 10 - 8 = 2\,\text{cm}$.
>   *(Probe über $a = \sqrt{h(2R - h)} = \sqrt{2 \cdot 18} = 6\,\text{cm}$ stimmt!)*
> - Volumen der Kappe:
>   $$V_{\text{Kappe}} = \frac{\pi h^2}{3}(3R - h) = \frac{\pi \cdot 4}{3}(30 - 2) = \frac{112\pi}{3} \approx 117.29\,\text{cm}^3$$
> - Gekrümmte Kappenfläche:
>   $$M_{\text{Kappe}} = 2\pi R h = 2\pi \cdot 10 \cdot 2 = 40\pi \approx 125.66\,\text{cm}^2$$

> [!question] Aufgabe 6 (Mittel – Rotationskörper um die $x$-Achse)
> Berechne das Volumen des Rotationskörpers, der entsteht, wenn die Fläche zwischen den Graphen von $f(x) = \sqrt{x}$ und $g(x) = x^2$ im ersten Quadranten um die $x$-Achse rotiert.

> [!success]- Lösung anzeigen
> - **Schnittpunkte bestimmen:** $\sqrt{x} = x^2 \implies x = x^4 \implies x(x^3 - 1) = 0 \implies x_1 = 0, \; x_2 = 1$.
> - Auf $[0, 1]$ gilt $f(x) = \sqrt{x} \ge g(x) = x^2 \ge 0$.
> - **Hohlkörper-Formel:**
>   $$V_x = \pi \int_0^1 \Big((\sqrt{x})^2 - (x^2)^2\Big)\,\mathrm{d}x = \pi \int_0^1 (x - x^4)\,\mathrm{d}x = \pi \left[\frac{x^2}{2} - \frac{x^5}{5}\right]_0^1 = \pi \left(\frac{1}{2} - \frac{1}{5}\right) = \frac{3\pi}{10} \approx 0.942\,\text{VE}$$

> [!question] Aufgabe 7 (Mittel – Rotation um die $y$-Achse)
> Die Fläche zwischen der Kurve $y = \frac{1}{2}x^2$, der $y$-Achse und der Geraden $y = 4$ (für $x \ge 0$) rotiert um die $y$-Achse (es entsteht ein Paraboloid-Becher). Berechne das Volumen exakt auf zwei verschiedene Arten (Umkehrfunktion und Schalenmethode).

> [!success]- Lösung anzeigen
> - **Methode 1 (Umkehrfunktion):** Aus $y = \frac{1}{2}x^2$ folgt $x^2 = 2y$, die Grenzen sind $y \in [0, 4]$.
>   $$V_y = \pi \int_0^4 x^2\,\mathrm{d}y = \pi \int_0^4 2y\,\mathrm{d}y = \pi \left[y^2\right]_0^4 = 16\pi \approx 50.27\,\text{VE}$$
> - **Methode 2 (Schalenmethode):** Der Schnittpunkt mit $y = 4$ liegt bei $\frac{1}{2}x^2 = 4 \implies x = \sqrt{8} = 2\sqrt{2}$. Die Höhe einer Zylinderschale zwischen $y = \frac{1}{2}x^2$ und $y = 4$ ist $h(x) = 4 - \frac{1}{2}x^2$:
>   $$V_y = 2\pi \int_0^{2\sqrt{2}} x\!\left(4 - \frac{1}{2}x^2\right)\mathrm{d}x = 2\pi \left[2x^2 - \frac{x^4}{8}\right]_0^{2\sqrt{2}} = 2\pi \left(16 - \frac{64}{8}\right) = 2\pi \cdot 8 = 16\pi$$
> Beide Methoden liefern exakt $16\pi\,\text{VE}$!

> [!question] Aufgabe 8 (Mittel – Pyramidenstumpf mit regelmässiger Sechseckgrundfläche)
> Ein regelmässiger sechsseitiger Pyramidenstumpf hat die untere Grundkante $a_1 = 8\,\text{cm}$, die obere Deckkante $a_2 = 5\,\text{cm}$ und die Höhe $h = 10\,\text{cm}$. Berechne das Volumen $V$ und die Länge einer Seitenkante $s$.

> [!success]- Lösung anzeigen
> - Fläche eines regelmässigen Sechsecks der Seite $a$: $G = 6 \cdot \frac{a^2\sqrt{3}}{4} = \frac{3\sqrt{3}}{2} a^2$.
> - Damit: $G_1 = 96\sqrt{3}\,\text{cm}^2$, $G_2 = \frac{75\sqrt{3}}{2}\,\text{cm}^2 = 37.5\sqrt{3}\,\text{cm}^2$.
> - Geometrisches Mittel: $\sqrt{G_1 G_2} = \frac{3\sqrt{3}}{2} a_1 a_2 = \frac{3\sqrt{3}}{2} \cdot 40 = 60\sqrt{3}\,\text{cm}^2$.
> - **Volumen:**
>   $$V = \frac{h}{3}\!\left(G_1 + \sqrt{G_1 G_2} + G_2\right) = \frac{10}{3} \cdot 193.5\sqrt{3} = 645\sqrt{3} \approx 1117.17\,\text{cm}^3$$
> - **Seitenkante $s$:** Beim regelmässigen Sechseck entspricht der Umkreisradius der Seitenlänge ($r_{u,1} = a_1 = 8$, $r_{u,2} = a_2 = 5$). Im Meridian-Trapez gilt:
>   $$s = \sqrt{h^2 + (a_1 - a_2)^2} = \sqrt{10^2 + (8 - 5)^2} = \sqrt{109} \approx 10.44\,\text{cm}$$

> [!question] Aufgabe 9 (Mittel – Direkter Beweis & Kontraposition)
> Beweise sauber:
> (a) **Direkt:** Die Summe von fünf aufeinanderfolgenden ganzen Zahlen ist stets durch $5$ teilbar.
> (b) **Kontraposition:** Für jede ganze Zahl $n$ gilt: Wenn $3n + 2$ ungerade ist, dann ist $n$ ungerade.

> [!success]- Lösung anzeigen
> (a) **Direkter Beweis:** Stelle die fünf aufeinanderfolgenden Zahlen als $n, n+1, n+2, n+3, n+4$ ($n \in \mathbb{Z}$) dar. Ihre Summe beträgt:
> $$S = n + (n+1) + (n+2) + (n+3) + (n+4) = 5n + 10 = 5(n + 2)$$
> Da $n + 2 \in \mathbb{Z}$, ist $S$ ein ganzzahliges Vielfaches von $5$. $\square$
>
> (b) **Kontraposition:** Zu zeigen ist die logisch äquivalente Aussage: *Wenn $n$ gerade ist, dann ist $3n + 2$ gerade.*
> Ist $n$ gerade, so existiert $k \in \mathbb{Z}$ mit $n = 2k$. Einsetzen liefert:
> $$3n + 2 = 3(2k) + 2 = 6k + 2 = 2(3k + 1)$$
> Da $3k + 1 \in \mathbb{Z}$, ist $3n + 2$ gerade. Durch Kontraposition folgt die ursprüngliche Behauptung. $\square$

> [!question] Aufgabe 10 (Prüfungsniveau – Indirekter Beweis: $\sqrt{3} \notin \mathbb{Q}$)
> Beweise mithilfe eines indirekten Beweises (Widerspruchsbeweis), dass $\sqrt{3}$ irrational ist. *(Begründe dabei sauber, warum aus $3 \mid p^2$ auch $3 \mid p$ folgt!)*

> [!success]- Lösung anzeigen
> **Hilfssatz (Kontraposition):** Wenn $p \in \mathbb{Z}$ nicht durch $3$ teilbar ist, so hat $p$ die Form $3k + 1$ oder $3k + 2$.
> - $(3k + 1)^2 = 9k^2 + 6k + 1 = 3(3k^2 + 2k) + 1$ (Rest $1$).
> - $(3k + 2)^2 = 9k^2 + 12k + 4 = 3(3k^2 + 4k + 1) + 1$ (Rest $1$).
> In beiden Fällen ist $p^2$ nicht durch $3$ teilbar. Per Kontraposition gilt: **$3 \mid p^2 \implies 3 \mid p$**.
>
> **Hauptbeweis:** Angenommen, $\sqrt{3} \in \mathbb{Q}$. Dann existieren teilerfremde $p, q \in \mathbb{N}$ ($\operatorname{ggT}(p, q) = 1$) mit $\sqrt{3} = \frac{p}{q}$.
> 1. Quadrieren: $p^2 = 3q^2 \implies 3 \mid p^2$. Nach dem Hilfssatz folgt $3 \mid p$, also $p = 3m$ ($m \in \mathbb{N}$).
> 2. Einsetzen: $(3m)^2 = 3q^2 \iff 9m^2 = 3q^2 \iff q^2 = 3m^2 \implies 3 \mid q^2$.
> 3. Nach dem Hilfssatz folgt auch $3 \mid q$.
> 4. **Widerspruch:** Sowohl $p$ als auch $q$ sind durch $3$ teilbar, entgegen der Annahme $\operatorname{ggT}(p, q) = 1$. Somit gilt $\sqrt{3} \notin \mathbb{Q}$. $\square$

> [!question] Aufgabe 11 (Prüfungsniveau – Vollständige Induktion: Quadratzahlensumme)
> Beweise mittels vollständiger Induktion, dass für alle $n \in \mathbb{N}$ gilt:
> $$\sum_{k=1}^{n} k^2 = \frac{n(n+1)(2n+1)}{6}$$

> [!success]- Lösung anzeigen
> 1. **IA ($n = 1$):** Linke Seite: $1^2 = 1$. Rechte Seite: $\frac{1 \cdot 2 \cdot 3}{6} = 1$. Stimmt!
> 2. **IV:** Für ein beliebiges, festes $n \in \mathbb{N}$ gelte $\sum_{k=1}^{n} k^2 = \frac{n(n+1)(2n+1)}{6}$.
> 3. **IS ($n \to n+1$):**
>    $$\begin{aligned}
>    \sum_{k=1}^{n+1} k^2 &= \left(\sum_{k=1}^{n} k^2\right) + (n+1)^2 \stackrel{\text{IV}}{=} \frac{n(n+1)(2n+1)}{6} + \frac{6(n+1)^2}{6} \\
>    &= \frac{(n+1)\big[n(2n+1) + 6(n+1)\big]}{6} \\
>    &= \frac{(n+1)(2n^2 + 7n + 6)}{6} \\
>    &= \frac{(n+1)(n+2)(2n+3)}{6}
>    \end{aligned}$$
>    *(Kontrolle: $(n+2)(2n+3) = 2n^2 + 3n + 4n + 6 = 2n^2 + 7n + 6$.)*
>    Dies entspricht genau der Formel für $n+1$. Damit gilt die Aussage für alle $n \in \mathbb{N}$. $\square$

> [!question] Aufgabe 12 (Prüfungsniveau – Einbeschriebene Extremwertaufgabe in der Stereometrie)
> Einem geraden Kreiskegel mit festem Radius $R$ und fester Höhe $H$ wird ein gerader Kreiszylinder so einbeschrieben, dass seine Grundfläche auf der Kegelgrundfläche liegt und sein oberer Rand den Kegelmantel berührt. Bestimme den Radius $r$ und die Höhe $h$ des Zylinders mit dem **maximalen Volumen** sowie das Verhältnis $V_{\text{Zylinder, max}} : V_{\text{Kegel}}$.

> [!success]- Lösung anzeigen
> 1. **Nebenbedingung (Strahlensatz im Axialschnitt):**
>    $$\frac{h}{H} = \frac{R - r}{R} \implies h(r) = H\!\left(1 - \frac{r}{R}\right) \quad \text{für } r \in [0, R]$$
> 2. **Zielfunktion:**
>    $$V(r) = \pi r^2 h(r) = \pi H\!\left(r^2 - \frac{r^3}{R}\right)$$
> 3. **Ableiten und Nullstellen bestimmen:**
>    $$V'(r) = \pi H\!\left(2r - \frac{3r^2}{R}\right) = \pi H r\!\left(2 - \frac{3r}{R}\right) = 0$$
>    Lösungen: $r_1 = 0$ (Randminimum, $V = 0$) und $r_2 = \frac{2}{3}R$.
> 4. **Zweite Ableitung (Maximum bestätigen):**
>    $$V''(r) = \pi H\!\left(2 - \frac{6r}{R}\right) \implies V''\!\left(\frac{2}{3}R\right) = \pi H (2 - 4) = -2\pi H < 0 \implies \text{Maximum!}$$
> 5. **Höhe und Volumenverhältnis:**
>    - $h_{\text{opt}} = H\!\left(1 - \frac{2}{3}\right) = \frac{1}{3}H$.
>    - $V_{\text{Zylinder, max}} = \pi\!\left(\frac{2}{3}R\right)^2 \!\cdot \frac{1}{3}H = \frac{4}{27}\pi R^2 H$.
>    - Da $V_{\text{Kegel}} = \frac{1}{3}\pi R^2 H = \frac{9}{27}\pi R^2 H$, lautet das universelle Verhältnis:
>      $$\frac{V_{\text{Zylinder, max}}}{V_{\text{Kegel}}} = \frac{4}{9} \approx 44.4\,\%$$

> [!question] Aufgabe 13 (Prüfungsniveau – Rotationskörper & Verschobene Achse)
> Gegeben ist die Parabel $f(x) = -x^2 + 4x$ im Intervall $[0, 4]$. Das von ihr und der Geraden $y = 0$ begrenzte Flächenstück rotiert um die Gerade $y = 4$. Berechne das Volumen des entstandenen Körpers.

> [!success]- Lösung anzeigen
> Das Flächenstück hat die Form eines Hügels zwischen $x = 0$ und $x = 4$, dessen Scheitel bei $(2 \mid 4)$ genau die Rotationsachse $y = 4$ berührt.
> - **Abstand zur Achse $y = 4$:** Für $x \in [0, 4]$ liegt der Graph unterhalb von $y = 4$.
>   - **Äusserer Radius** (zu $y = 0$): $R = 4$.
>   - **Innerer Radius** (zur Parabel $f(x)$): $r(x) = 4 - f(x) = 4 - (-x^2 + 4x) = x^2 - 4x + 4 = (x - 2)^2$.
> - **Hohlkörper-Volumen (Zylinder minus innerer Rotationskörper):**
>   $$\begin{aligned}
>   V &= \pi \int_0^4 \Big(R^2 - \big(r(x)\big)^2\Big)\,\mathrm{d}x = \pi \int_0^4 \Big(16 - (x - 2)^4\Big)\,\mathrm{d}x \\
>   &= \pi \left[16x - \frac{(x - 2)^5}{5}\right]_0^4 = \pi \left[\left(64 - \frac{32}{5}\right) - \left(0 - \frac{-32}{5}\right)\right] \\
>   &= \pi \left(64 - \frac{64}{5}\right) = \frac{256\pi}{5} \approx 160.85\,\text{VE}
>   \end{aligned}$$

> [!question] Aufgabe 14 (Prüfungsniveau – Beweisaufgabe Kreisgeometrie: Satz vom Sehnenviereck)
> Beweise die eine Richtung des Satzes vom Sehnenviereck: *Liegen die vier Eckpunkte eines konvexen Vierecks $ABCD$ auf einem Kreis, so beträgt die Summe zweier gegenüberliegender Innenwinkel stets $180^\circ$.*

> [!success]- Lösung anzeigen
> **Voraussetzung:** Die Punkte $A, B, C, D$ liegen in dieser Reihenfolge auf einem Kreis mit Mittelpunkt $M$.
> **Behauptung:** $\alpha + \gamma = 180^\circ$ (und analog $\beta + \delta = 180^\circ$).
>
> **Beweis:**
> 1. Zeichne die Radien $MB$ und $MD$. Sie teilen den Vollwinkel um $M$ in zwei Zentriwinkel:
>    - $\mu_1$ auf der Seite von $C$ (gehört zum Peripheriewinkel $\alpha = \angle BAD$).
>    - $\mu_2$ auf der Seite von $A$ (gehört zum Peripheriewinkel $\gamma = \angle BCD$).
> 2. Nach dem **Zentri-Peripheriewinkelsatz** gilt für jeden der beiden Winkel:
>    $$\mu_1 = 2\alpha \quad \text{und} \quad \mu_2 = 2\gamma$$
> 3. Da $\mu_1$ und $\mu_2$ zusammen den Vollwinkel um $M$ bilden, gilt:
>    $$\mu_1 + \mu_2 = 360^\circ \implies 2\alpha + 2\gamma = 360^\circ \implies \alpha + \gamma = 180^\circ$$
> 4. Wegen der Winkelsumme im Viereck ($\alpha + \beta + \gamma + \delta = 360^\circ$) folgt unmittelbar auch $\beta + \delta = 180^\circ$. $\square$

---

## Active Recall (Selbsttest)

#flashcards

**Wie lautet die Volumenformel eines Pyramidenstumpfs mit Grundfläche $G_1$, Deckfläche $G_2$ und Höhe $h$?** :: $V = \frac{h}{3}\left(G_1 + \sqrt{G_1 G_2} + G_2\right)$.
**Wie hängen Kegelradius $r$, Mantellinie $s$ und Mittelpunktswinkel $\varphi$ der abgewickelten Mantelfläche zusammen?** :: $\frac{r}{s} = \frac{\varphi}{360^\circ}$ bzw. im Bogenmass $\varphi_{\text{rad}} = \frac{2\pi r}{s}$.
**Was besagt das Prinzip von Cavalieri?** :: Zwei Körper gleicher Höhe haben dasselbe Volumen, wenn ihre Schnittflächen parallel zu einer festen Grundebene in jeder Höhe $z$ denselben Flächeninhalt besitzen.
**Wie lautet die Formel für die gekrümmte Fläche einer Kugelkappe (Kugelsegment) mit Kugelradius $R$ und Kappenhöhe $h$?** :: $M_{\text{Kappe}} = 2\pi R h$ (unabhängig vom Schnittradius!).
**Welcher Fehler passiert bei Rotationshohlkörpern zwischen $f$ und $g$ am häufigsten?** :: Es wird $\int (f(x) - g(x))^2\,\mathrm{d}x$ statt korrekt $\int (f(x)^2 - g(x)^2)\,\mathrm{d}x$ gerechnet (Kreisringprinzip: erst quadrieren, dann subtrahieren!).
**Wie berechnet man das Volumen bei Rotation um die $y$-Achse mithilfe der Schalenmethode (für $0 \le a < b$ und $f(x) \ge 0$)?** :: $V_y = 2\pi \int_a^b x \cdot f(x)\,\mathrm{d}x$.
**Was ist die häufigste Fehlerquelle beim 2. Strahlensatz?** :: Dass im Nenner nur der Zwischenabschnitt $AA'$ statt der Gesamtstrecke ab dem Zentrum $ZA'$ eingesetzt wird. Korrekt: $\frac{AB}{A'B'} = \frac{ZA}{ZA'}$.
**Wie skalieren Länge, Fläche und Volumen bei einer Ähnlichkeitsabbildung mit Faktor $k$?** :: Längen mit $k$, Flächen mit $k^2$, Volumina (und Massen bei gleicher Dichte) mit $k^3$.
**Wann besitzt ein konvexes Viereck einen Umkreis (Sehnenviereck) und wann einen Inkreis (Tangentenviereck)?** :: Umkreis (Sehnenviereck): $\alpha + \gamma = \beta + \delta = 180^\circ$. Inkreis (Tangentenviereck): $a + c = b + d$.
**Was besagt der Sehnensatz für zwei sich in $S$ schneidende Sehnen $AB$ und $CD$?** :: $\overline{AS} \cdot \overline{BS} = \overline{CS} \cdot \overline{DS}$ (folgt über WW-Ähnlichkeit der Dreiecke $\triangle ACS \sim \triangle DBS$).
**Wie unterscheidet sich ein Beweis durch Kontraposition von einem indirekten Widerspruchsbeweis?** :: Bei der Kontraposition beweist man direkt $\neg B \implies \neg A$. Beim Widerspruchsbeweis nimmt man $A \land \neg B$ an und leitet einen logischen Widerspruch her.
**Was ist der zentrale Stolperstein beim Satz von Euklid (unendlich viele Primzahlen) in der mündlichen Prüfung?** :: Zu behaupten, $N = p_1 p_2 \cdots p_n + 1$ sei selbst immer eine Primzahl. Richtig ist: $N$ besitzt einen Primteiler, der nicht in der Liste vorkommt.
**Welche drei Pflichtschritte umfasst die vollständige Induktion?** :: 1. Induktionsanfang (IA: kleinstes $n_0$ prüfen), 2. Induktionsvoraussetzung (IV: Gültigkeit für festes $n$ annehmen), 3. Induktionsschritt (IS: aus IV die Aussage für $n+1$ ableiten).
**Welchen Anteil am Kegelvolumen hat der grösste einem geraden Kreiskegel einbeschriebene Zylinder?** :: Exakt $\frac{4}{9}$ (ca. $44.4\,\%$), erreicht bei $r = \frac{2}{3}R$ und $h = \frac{1}{3}H$.
**Wie lautet die Formel für das Volumen eines Rotationskörpers bei Rotation von $f(x)$ um die waagrechte Gerade $y = y_0$?** :: $V = \pi \int_a^b (f(x) - y_0)^2\,\mathrm{d}x$.
**Warum gilt die Volumenformel $V = \frac{1}{3}\pi r^2 h$ auch für einen schiefen Kreiskegel, nicht aber $M = \pi r s$?** :: Wegen Cavalieri bleibt die Schnittfläche in jeder Höhe $z$ unverändert (also auch $V$). Die Mantellinien haben jedoch unterschiedliche Längen, sodass die Symmetrie der Mantelfläche verloren geht.
**Wie lautet der Zusammenhang zwischen Kugelvolumen $V(r)$ und Kugeloberfläche $O(r)$ über die Differentialrechnung?** :: $O(r) = \frac{\mathrm{d}V}{\mathrm{d}r} = \frac{\mathrm{d}}{\mathrm{d}r}\!\left(\frac{4}{3}\pi r^3\right) = 4\pi r^2$.
**Welcher Ähnlichkeitssatz wird bei Kreisgeometrie-Beweisen am häufigsten verwendet?** :: Der Satz **WW** (Winkel-Winkel), meist kombiniert mit Scheitelwinkeln und Peripheriewinkeln über demselben Bogen.
