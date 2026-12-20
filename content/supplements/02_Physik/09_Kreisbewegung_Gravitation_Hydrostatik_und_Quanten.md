---
title: "09 Kreisbewegung, Gravitation, Hydrostatik und Quanten"
subject: "Physik"
chapter: 9
tags:
  - passerelle2027
  - physik
  - kreisbewegung
  - gravitation
  - hydrostatik
  - wechselstrom
  - quantenphysik
bm_gap: "hoch"
status: "offen"
estimated_hours: 12
---

# 09 Kreisbewegung, Gravitation, Hydrostatik und Quanten

Dieses Vertiefungskapitel schliesst zentrale thematische Lücken zwischen dem Berufsmaturitätsstoff und den Anforderungen der eidgenössischen Passerelle-Prüfung (SMK-2023). Die fünf Themenblöcke — Kreisbewegung, Gravitation, Hydrostatik/Hydrodynamik, Wechselstrom/Transformator und Quantenphysik — werden in der Prüfung häufig kombiniert abgefragt: beispielsweise eine Kreisbewegung im Gravitationsfeld, ein Energieerhaltungsansatz im Looping oder eine Verknüpfung von Photoeffekt und de-Broglie-Wellenlänge.

> [!info] Einordnung für die Passerelle-Prüfung
> In den hier behandelten Gebieten zählen weniger auswendig gelernte Sonderformeln als **saubere Freikörperbilder**, **Erhaltungssätze** und **präzise Einheitenkontrolle**. Insbesondere die Unterscheidung zwischen Effektiv- und Scheitelwerten beim Wechselstrom sowie die Vorzeichenkonvention der potentiellen Gravitationsenergie sind klassische Fehlerquellen.

## Lernziele (SMK-Richtlinien)

- [ ] Ich kann die kinematischen Grössen der gleichförmigen und ungleichförmigen Kreisbewegung ($\omega, f, T, v, a_z, a_t$) definieren, umrechnen und auf technische sowie natürliche Systeme anwenden.
- [ ] Ich kann für Kurvenfahrt, Kurvenüberhöhung, Looping und konisches Pendel ein korrektes Kräftegleichgewicht bzw. das zweite Newtonsche Gesetz in radialer Richtung aufstellen.
- [ ] Ich kann das Newtonsche Gravitationsgesetz und die drei Keplerschen Gesetze zur Berechnung von Bahngeschwindigkeiten, Umlaufzeiten, Fluchtgeschwindigkeiten und geostationären Orbits anwenden.
- [ ] Ich kann die Gravitationsfeldstärke $\vec{g}$ und die potentielle Energie $E_{\text{pot}}(r) = -G\frac{Mm}{r}$ korrekt interpretieren und für Energiebilanzen im Zentralfeld nutzen.
- [ ] Ich kann Schweredruck, Pascalsches Prinzip und Archimedisches Auftriebsprinzip auf statische Fluidprobleme anwenden.
- [ ] Ich kann Kontinuitätsgleichung, Bernoulli-Gleichung, Venturi-Effekt und das Torricelli-Theorem bei idealen Strömungen sicher einsetzen.
- [ ] Ich kann Effektiv- und Scheitelwerte sinusförmiger Wechselgrössen ineinander umrechnen sowie induktiven ($X_L$) und kapazitiven ($X_C$) Blindwiderstand inklusive Phasenverschiebung deuten.
- [ ] Ich kann idealen und realen Transformator quantitativ berechnen und begründen, weshalb Hochspannungsübertragung die Leitungsverluste drastisch senkt.
- [ ] Ich kann den äusseren Photoeffekt (Einstein-Gleichung, Austrittsarbeit, Gegenspannung), die de-Broglie-Wellenlänge, Elektronenbeugung und die Heisenbergsche Unschärferelation rechnerisch lösen.

---

## 1. Gleichförmige und ungleichförmige Kreisbewegung

### 1.1 Kinematik der gleichförmigen Kreisbewegung

Bewegt sich ein Körper auf einer Kreisbahn mit konstantem Radius $r$ und konstanter Bahngeschwindigkeit $v$, spricht man von einer **gleichförmigen Kreisbewegung**. Obwohl der Betrag $|\vec{v}| = v$ unverändert bleibt, ändert sich die **Richtung** des Geschwindigkeitsvektors ständig. Folglich ist die Kreisbewegung immer eine **beschleunigte Bewegung**.

| Physikalische Grösse | Symbol | Definition / Formel | SI-Einheit | Bedeutung |
| :--- | :---: | :--- | :---: | :--- |
| Umlaufzeit (Periode) | $T$ | Zeit für einen vollen Umlauf | $\text{s}$ | $T = \frac{1}{f}$ |
| Drehzahl / Frequenz | $f$ | Umläufe pro Sekunde | $\text{Hz} = \text{s}^{-1}$ | $f = \frac{1}{T}$ |
| Winkelgeschwindigkeit | $\omega$ | $\omega = \frac{\Delta \varphi}{\Delta t} = \frac{2\pi}{T} = 2\pi f$ | $\text{rad}\,\text{s}^{-1}$ | Überstrichener Winkel pro Zeit |
| Bahngeschwindigkeit | $v$ | $v = \frac{2\pi r}{T} = 2\pi r f = \omega r$ | $\text{m}\,\text{s}^{-1}$ | Tangentiale Geschwindigkeit |
| Zentripetalbeschleunigung | $a_z$ | $a_z = \frac{v^2}{r} = \omega^2 r = \frac{4\pi^2 r}{T^2}$ | $\text{m}\,\text{s}^{-2}$ | Stets radial zum Kreismittelpunkt |
| Zentripetalkraft | $F_z$ | $F_z = m a_z = \frac{m v^2}{r} = m \omega^2 r$ | $\text{N}$ | Resultierende Kraft nach innen |

> [!warning] Prüfungsfalle: «Zentripetalkraft» ist keine neue Kraftart!
> In einem Freikörperbild darf die Zentripetalkraft $F_z$ **niemals** zusätzlich zu den realen Wechselwirkungskräften eingezeichnet werden. Sie ist ausschliesslich die **Summe** (Resultierende) der radial nach innen wirkenden realen Kräfte — zum Beispiel Haftreibungskraft, Seilkraft, Normalkraft oder Gravitationskraft.

### 1.2 Ungleichförmige Kreisbewegung

Ändert sich bei einer Kreisbewegung zusätzlich der Betrag der Bahngeschwindigkeit $v(t)$, liegt eine **ungleichförmige Kreisbewegung** vor. Die Gesamtbeschleunigung $\vec{a}$ setzt sich dann orthogonal aus zwei Komponenten zusammen:

- **Radial- bzw. Zentripetalbeschleunigung:** $a_z = \frac{v^2}{r}$ (zeigt zum Zentrum und ändert die *Richtung* von $\vec{v}$).
- **Tangentialbeschleunigung:** $a_t = \frac{\mathrm{d}v}{\mathrm{d}t} = \alpha \cdot r$ mit der Winkelbeschleunigung $\alpha = \frac{\mathrm{d}\omega}{\mathrm{d}t}$ (liegt tangential zur Bahn und ändert den *Betrag* von $\vec{v}$).

Da $\vec{a}_z \perp \vec{a}_t$ gilt, folgt für den Betrag der Gesamtbeschleunigung:

$$a_{\text{ges}} = \sqrt{a_z^2 + a_t^2} = \sqrt{\left(\frac{v^2}{r}\right)^2 + (\alpha r)^2}$$

Bei konstanter Winkelbeschleunigung $\alpha$ gelten die direkten Rotationsanalogien zu den linearen Bewegungsgleichungen:

$$\omega(t) = \omega_0 + \alpha t, \qquad \varphi(t) = \varphi_0 + \omega_0 t + \frac{1}{2}\alpha t^2, \qquad \omega^2 - \omega_0^2 = 2\alpha\,\Delta\varphi$$

### 1.3 Klassische Standardanwendungen

```mermaid
flowchart LR
    A["Kreisbewegung (r, v)"] --> B["Ebene Kurve"]
    A --> C["Überhöhte Kurve"]
    A --> D["Vertikaler Looping"]
    A --> E["Konisches Pendel"]
    B --> B1["F_z = F_Haft = μ_H · m · g"]
    C --> C1["tan(α) = v² / (r · g)"]
    D --> D1["Oben: F_N + F_G = m · v² / r"]
    E --> E1["tan(θ) = v² / (r · g) = ω² · r / g"]
```

#### Ebene Kurve und Haftreibung
Auf einer ebenen Fahrbahn liefert allein die Haftreibungskraft $F_H \le \mu_H F_N = \mu_H m g$ die notwendige Zentripetalkraft:

$$\frac{m v_{\max}^2}{r} = \mu_H m g \implies v_{\max} = \sqrt{\mu_H g r}$$

Bemerkenswert ist die Unabhängigkeit von der Masse $m$: Ein leichter Kleinwagen und ein schwerer Lastwagen haben bei gleichem Haftreibungskoeffizienten $\mu_H$ dieselbe theoretische Grenzgeschwindigkeit.

#### Kurvenüberhöhung (Banked Curve)
Wird eine Strasse oder Eisenbahnschiene um den Winkel $\alpha$ nach innen geneigt, übernimmt die horizontale Komponente der Normalkraft $F_N$ die Zentripetalkraft ganz oder teilweise. Für die **Idealgeschwindigkeit** (keine seitliche Reibungskraft erforderlich) gilt:

- Vertikal: $F_N \cos\alpha = m g$
- Horizontal (radial): $F_N \sin\alpha = \frac{m v^2}{r}$

Division der zweiten Gleichung durch die erste liefert die elegante Beziehung:

$$\tan\alpha = \frac{v^2}{r g}$$

Fährt ein Fahrzeug **schneller** als diese Idealgeschwindigkeit, wirkt die Haftreibungskraft schräg nach *unten* entlang der Fahrbahn; fährt es **langsamer**, wirkt sie schräg nach *oben*, um ein Abrutschen zum Kurveninneren zu verhindern.

#### Vertikaler Looping
Bei einem Looping mit Radius $r$ wirken im **höchsten Punkt (Scheitelpunkt)** sowohl die Gewichtskraft $\vec{F}_G$ als auch die von der Schiene ausgeübte Normalkraft $\vec{F}_N$ radial nach unten (zum Mittelpunkt). Damit der Wagen den Kontakt nicht verliert, muss $F_N \ge 0$ bleiben:

$$F_N + m g = \frac{m v_{\text{oben}}^2}{r}$$

Im Grenzfall des gerade noch sicheren Durchfahrens ($F_N = 0$) ergibt sich die **Mindestgeschwindigkeit im Scheitelpunkt**:

$$v_{\text{oben,min}} = \sqrt{g r}$$

Soll ein Wagen aus der Ruhe von einer Höhe $h$ über dem tiefsten Punkt starten (reibungslos), liefert der Energieerhaltungssatz mit der Höhe des Scheitelpunkts $2r$:

$$m g h = m g (2r) + \frac{1}{2} m v_{\text{oben,min}}^2 = 2 m g r + \frac{1}{2} m g r = \frac{5}{2} m g r \implies h_{\min} = 2{,}5\,r$$

Im **tiefsten Punkt** zeigt $\vec{F}_N$ nach oben und $\vec{F}_G$ nach unten, sodass die Schiene die maximale Kraft aufnehmen muss:

$$F_{N,\text{unten}} = \frac{m v_{\text{unten}}^2}{r} + m g$$

Bei reibungsfreier Einfahrt ab $h_{\min} = 2{,}5\,r$ ist $v_{\text{unten}}^2 = 5 g r$, womit die Fahrgäste im tiefsten Punkt $F_{N,\text{unten}} = 6\,mg$ (also «$6\,g$») spüren.

#### Konisches Pendel
Eine Masse $m$ an einem masselosen Faden der Länge $L$ beschreibt einen horizontalen Kreis mit Radius $r = L \sin\theta$, wobei $\theta$ der konstante Auslenkwinkel zur Vertikalen ist. Die Seilkraft $F_S$ zerlegt sich in:

- Vertikal: $F_S \cos\theta = m g$
- Horizontal: $F_S \sin\theta = m \omega^2 r = m \omega^2 L \sin\theta$

Für $\theta > 0$ kürzt sich $\sin\theta$ heraus, und man erhält:

$$\cos\theta = \frac{g}{\omega^2 L} \implies T = 2\pi \sqrt{\frac{L \cos\theta}{g}}$$

Da $\cos\theta < 1$ ist, ist die Umlaufzeit eines konischen Pendels stets kleiner als die Schwingungsdauer eines mathematischen Fadenpendels gleicher Länge bei kleiner Amplitude ($T_0 = 2\pi\sqrt{L/g}$).

> [!example] Durchgerechnetes Beispiel: Kurvenüberhöhung
> Eine Autobahnkurve mit Radius $r = 120\,\text{m}$ ist mit $\alpha = 8{,}0^\circ$ überhöht. Berechnen Sie die Idealgeschwindigkeit in $\text{km}\,\text{h}^{-1}$ sowie die nötige Haftreibungszahl $\mu_H$ bei trockener Fahrbahn für $v = 100\,\text{km}\,\text{h}^{-1}$ ohne Überhöhung.
>
> **Lösung:**
> 1. Idealgeschwindigkeit: $v_{\text{ideal}} = \sqrt{r g \tan\alpha} = \sqrt{120\,\text{m} \cdot 9{,}81\,\text{m}\,\text{s}^{-2} \cdot \tan(8{,}0^\circ)} = \sqrt{165{,}5} \approx 12{,}9\,\text{m}\,\text{s}^{-1} \approx 46{,}3\,\text{km}\,\text{h}^{-1}$.
> 2. Ohne Überhöhung bei $v = 100/3{,}6 = 27{,}78\,\text{m}\,\text{s}^{-1}$: $\mu_H = \frac{v^2}{r g} = \frac{27{,}78^2}{120 \cdot 9{,}81} \approx 0{,}66$.

---

## 2. Gravitation und Keplersche Gesetze

### 2.1 Newtonsches Gravitationsgesetz und Gravitationsfeldstärke

Zwei punktförmige oder kugelsymmetrische Massen $M$ und $m$ im Schwerpunktsabstand $r$ ziehen sich gegenseitig mit der betragsmässig gleichen Gravitationskraft an:

$$F_G = G \frac{M m}{r^2}$$

mit der universellen Gravitationskonstanten $G = 6{,}674 \times 10^{-11}\,\text{N}\,\text{m}^2\,\text{kg}^{-2}$.

Die **Gravitationsfeldstärke** (Ortsfaktor) $\vec{g}$ am Ort einer Probemasse $m$ ist definiert als Kraft pro Masse:

$$g(r) = \frac{F_G}{m} = G \frac{M}{r^2}$$

An der Erdoberfläche ($r = R_E \approx 6{,}371 \times 10^6\,\text{m}$, $M_E \approx 5{,}972 \times 10^{24}\,\text{kg}$) liefert diese Formel $g(R_E) \approx 9{,}82\,\text{m}\,\text{s}^{-2}$. Beachten Sie, dass bei Satellitenaufgaben $r = R_E + h$ der Abstand vom **Erdmittelpunkt** ist und nicht die Flughöhe $h$ über dem Boden!

### 2.2 Die drei Keplerschen Gesetze

1. **Erstes Gesetz (Ellipsengesetz):** Jeder Planet bewegt sich auf einer Ellipse, in deren einem Brennpunkt die Sonne steht.
2. **Zweites Gesetz (Flächensatz):** Der Fahrstrahl (Verbindungsstrecke Sonne–Planet) überstreicht in gleichen Zeiten gleiche Flächen. Physikalisch entspricht dies der **Drehimpulserhaltung** ($L = m r v_\perp = \text{const.}$): Im sonnennächsten Punkt (Perihel) bewegt sich der Planet am schnellsten, im sonnenfernsten Punkt (Aphel) am langsamsten.
3. **Drittes Gesetz (Harmonisches Gesetz):** Für alle Körper, die dasselbe Zentralgestirn der Masse $M$ umkreisen, ist das Verhältnis aus dem Quadrat der Umlaufzeit $T$ und der dritten Potenz der grossen Halbachse $a$ konstant:

$$\frac{T^2}{a^3} = \frac{4\pi^2}{G M} = \text{const.}$$

Für nahezu kreisförmige Orbits ($a \approx r$) lässt sich das dritte Keplersche Gesetz unmittelbar durch Gleichsetzen von Gravitations- und Zentripetalkraft herleiten:

$$G \frac{M m}{r^2} = m \frac{4\pi^2 r}{T^2} \implies \frac{T^2}{r^3} = \frac{4\pi^2}{G M}$$

> [!tip] Schnelles Verhältnisrechnen mit Kepler III
> Bei Vergleichen zweier Satelliten um **denselben** Zentralkörper kürzen sich $G$, $M$ und $4\pi^2$ vollständig heraus:
> $$\left(\frac{T_1}{T_2}\right)^2 = \left(\frac{r_1}{r_2}\right)^3$$
> So entfällt das Eintippen fehleranfälliger Zehnerpotenzen in den Taschenrechner.

### 2.3 Kreisbahngeschwindigkeit und geostationärer Orbit

Setzt man $G \frac{M m}{r^2} = \frac{m v_K^2}{r}$ nach $v_K$ frei, erhält man die **erste kosmische Geschwindigkeit** (Kreisbahngeschwindigkeit):

$$v_K(r) = \sqrt{\frac{G M}{r}}$$

Ein **geostationärer Satellit** steht scheinbar unbeweglich über einem Punkt des Äquators. Dazu muss er drei Bedingungen erfüllen:
1. Bahnebene liegt in der Äquatorebene.
2. Umlaufsinn entspricht dem Drehsinn der Erde (West nach Ost).
3. Umlaufzeit entspricht einem **siderischen Tag**: $T_{\text{sid}} = 23\,\text{h}\,56\,\text{min}\,4\,\text{s} \approx 86\,164\,\text{s}$ (in Standardaufgaben häufig gerundet als $86\,400\,\text{s}$).

Daraus folgt der geostationäre Bahnradius:

$$r_{\text{geo}} = \sqrt[3]{\frac{G M_E T_{\text{sid}}^2}{4\pi^2}} \approx 4{,}216 \times 10^7\,\text{m} \approx 42\,160\,\text{km}$$

Die Flughöhe über dem Äquator beträgt somit $h_{\text{geo}} = r_{\text{geo}} - R_E \approx 35\,790\,\text{km}$.

### 2.4 Potentielle Energie im Gravitationsfeld und Fluchtgeschwindigkeit

Die Näherung $E_{\text{pot}} = m g h$ gilt nur für $h \ll R_E$ bei nahezu konstantem $g$. Für grosse Distanzen muss die Arbeit gegen die veränderliche Gravitationskraft integriert werden. Man legt den Nullpunkt der potentiellen Energie zweckmässig ins Unendliche ($E_{\text{pot}}(\infty) = 0$):

$$E_{\text{pot}}(r) = -G \frac{M m}{r}$$

Das Minuszeichen zeigt an, dass der Körper im Gravitationsfeld **gebunden** ist: Man muss positive Arbeit verrichten, um ihn aus dem «Potentialtrichter» nach unendlich zu befördern.

Für einen Körper auf einer **Kreisbahn** gilt stets der bemerkenswerte Zusammenhang (Virialsatz):

$$E_{\text{kin}} = \frac{1}{2} m v_K^2 = +\frac{1}{2} G \frac{M m}{r}, \qquad E_{\text{pot}} = -G \frac{M m}{r}, \qquad E_{\text{ges}} = E_{\text{kin}} + E_{\text{pot}} = -\frac{1}{2} G \frac{M m}{r}$$

Die Gesamtenergie eines gebundenen Satelliten ist immer **negativ** ($E_{\text{ges}} < 0$).

Um der Anziehungskraft des Zentralkörpers vollständig zu entkommen, muss mindestens $E_{\text{ges}} = 0$ erreicht werden:

$$\frac{1}{2} m v_F^2 - G \frac{M m}{r} = 0 \implies v_F = \sqrt{\frac{2 G M}{r}} = \sqrt{2}\,v_K$$

| Kennzahl (Erde, Start ab $R_E$) | Formel | Zahlenwert |
| :--- | :--- | :---: |
| Kreisbahngeschwindigkeit (1. kosmische) | $v_K = \sqrt{\frac{G M_E}{R_E}} = \sqrt{g R_E}$ | $\approx 7{,}91\,\text{km}\,\text{s}^{-1}$ |
| Fluchtgeschwindigkeit (2. kosmische) | $v_F = \sqrt{\frac{2 G M_E}{R_E}} = \sqrt{2}\,v_K$ | $\approx 11{,}19\,\text{km}\,\text{s}^{-1}$ |
| Geostationäre Bahngeschwindigkeit | $v_{\text{geo}} = \sqrt{\frac{G M_E}{r_{\text{geo}}}}$ | $\approx 3{,}07\,\text{km}\,\text{s}^{-1}$ |

> [!warning] Prüfungsfalle: Radius vs. Höhe über Oberfläche
> Bei einer Aufgabe zur Energie eines Satelliten in $h = 400\,\text{km}$ Höhe lautet die Energiedifferenz für das Heben von der Erdoberfläche $\Delta E_{\text{pot}} = G M_E m \left(\frac{1}{R_E} - \frac{1}{R_E + h}\right)$. Ein häufiger Fehler ist das Einsetzen von $h$ statt $R_E + h$ in den Nenner.

---

## 3. Hydrostatik und Hydrodynamik

### 3.1 Druck, Schweredruck und Pascalsches Prinzip

Der Druck $p$ ist der Quotient aus senkrecht auf eine Fläche wirkender Kraft und dem Flächeninhalt:

$$p = \frac{F_\perp}{A}, \qquad [p] = 1\,\text{Pa} = 1\,\text{N}\,\text{m}^{-2} \quad (1\,\text{bar} = 10^5\,\text{Pa})$$

In einer ruhenden, inkompressiblen Flüssigkeit der Dichte $\rho$ steigt der **hydrostatische Druck** (Schweredruck) linear mit der Tiefe $h$:

$$p(h) = p_0 + \rho g h$$

wobei $p_0$ der Umgebungsdruck an der Flüssigkeitsoberfläche ist (Luftdruck auf Meereshöhe $p_0 \approx 1{,}013 \times 10^5\,\text{Pa}$). Entscheidend ist das **hydrostatische Paradoxon**: Der Bodendruck hängt ausschliesslich von der Füllhöhe $h$ und der Dichte $\rho$ ab, nicht jedoch von der Gefässform oder der gesamten Flüssigkeitsmasse.

Das **Pascalsche Prinzip** besagt, dass sich ein von aussen auf eine eingeschlossene Flüssigkeit ausgeübter Druck in alle Richtungen ungeschwächt ausbreitet. Bei der hydraulischen Presse ($A_1 < A_2$) gilt:

$$p_1 = p_2 \implies \frac{F_1}{A_1} = \frac{F_2}{A_2} \implies F_2 = F_1 \frac{A_2}{A_1}$$

Aus Gründen der Energieerhaltung ($W_1 = W_2 \implies F_1 s_1 = F_2 s_2$) verlängert sich der erforderliche Hubweg $s_1$ im gleichen Verhältnis: $s_1 = s_2 \frac{A_2}{A_1}$.

### 3.2 Auftrieb und Archimedisches Prinzip

Ein vollständig oder teilweise in ein Fluid der Dichte $\rho_{\text{Fl}}$ eingetauchter Körper verdrängt ein Fluidvolumen $V_{\text{verdr}}$. Die Differenz der Schweredrücke zwischen Unter- und Oberseite erzeugt eine nach oben gerichtete **Auftriebskraft** $F_A$, die exakt der Gewichtskraft des verdrängten Fluids entspricht:

$$F_A = \rho_{\text{Fl}} \cdot V_{\text{verdr}} \cdot g$$

| Fall | Kräfteverhältnis | Dichtebedingung | Verhalten |
| :--- | :---: | :---: | :--- |
| Sinken | $F_A < F_G$ | $\rho_K > \rho_{\text{Fl}}$ | Körper sinkt beschleunigt zu Boden |
| Schweben | $F_A = F_G$ | $\rho_K = \rho_{\text{Fl}}$ | Körper verharrt in jeder Tiefe |
| Schwimmen | $F_A = F_G$ (teilweise eingetaucht) | $\rho_K < \rho_{\text{Fl}}$ | Eintauchanteil $\frac{V_{\text{verdr}}}{V_K} = \frac{\rho_K}{\rho_{\text{Fl}}}$ |

> [!example] Durchgerechnetes Beispiel: Eisberg
> Ein Eisberg ($\rho_{\text{Eis}} = 917\,\text{kg}\,\text{m}^{-3}$) schwimmt im Meerwasser ($\rho_{\text{MW}} = 1025\,\text{kg}\,\text{m}^{-3}$). Welcher Anteil seines Volumens ragt aus dem Wasser?
>
> **Lösung:**
> Im Gleichgewicht gilt $F_A = F_G \implies \rho_{\text{MW}} V_{\text{ein}} g = \rho_{\text{Eis}} V_{\text{ges}} g$.
> Der eingetauchte Anteil beträgt $\frac{V_{\text{ein}}}{V_{\text{ges}}} = \frac{917}{1025} \approx 0{,}895 = 89{,}5\,\%$.
> Somit ragen lediglich $1 - 0{,}895 = 10{,}5\,\%$ über die Wasseroberfläche hinaus.

### 3.3 Kontinuitätsgleichung und Bernoulli-Gleichung

Für eine stationäre Strömung eines **idealen Fluids** (inkompressibel, reibungsfrei, wirbelfrei) bleibt der **Volumenstrom** $I_V = \dot{V}$ entlang einer Stromröhre konstant (**Kontinuitätsgleichung**):

$$I_V = A_1 v_1 = A_2 v_2 = \text{const.}$$

Wird der Rohrquerschnitt verengt ($A_2 < A_1$), muss die Strömungsgeschwindigkeit zunehmen ($v_2 > v_1$).

Die **Bernoulli-Gleichung** formuliert die mechanische Energieerhaltung pro Volumeneinheit entlang einer Stromlinie:

$$p_1 + \rho g h_1 + \frac{1}{2}\rho v_1^2 = p_2 + \rho g h_2 + \frac{1}{2}\rho v_2^2 = \text{const.}$$

Dabei bezeichnet $p$ den **statischen Druck**, $\rho g h$ den **hydrostatischen Druck** und $\frac{1}{2}\rho v^2$ den **dynamischen Druck** (Staudruck).

```mermaid
flowchart LR
    In["Weites Rohr (A_1, v_1 klein, p_1 hoch)"] --> Eng["Venturi-Engstelle (A_2, v_2 gross, p_2 tief)"]
    Eng --> Out["Weites Rohr (A_3 = A_1, v_3 = v_1, p_3 = p_1)"]
```

#### Venturi-Effekt
In einer horizontalen Rohrleitung ($h_1 = h_2$) vereinfacht sich Bernoulli zu $p_1 + \frac{1}{2}\rho v_1^2 = p_2 + \frac{1}{2}\rho v_2^2$. Wo das Rohr enger wird, steigt $v$, weshalb der **statische Druck $p$ sinkt**. Aus der messbaren Druckdifferenz $\Delta p = p_1 - p_2$ lässt sich direkt die Strömungsgeschwindigkeit bestimmen:

$$\Delta p = \frac{1}{2}\rho (v_2^2 - v_1^2) = \frac{1}{2}\rho v_1^2 \left[\left(\frac{A_1}{A_2}\right)^2 - 1\right]$$

#### Torricelli-Ausflussgesetz
Tritt Flüssigkeit durch eine kleine Öffnung ($A_2 \ll A_1$) in der Tiefe $h$ unter dem offenen Flüssigkeitsspiegel eines grossen Behälters aus, herrscht sowohl an der Oberfläche als auch im freien Strahl derselbe Luftdruck ($p_1 = p_2 = p_0$), und die Sinkgeschwindigkeit des Spiegels ist vernachlässigbar ($v_1 \approx 0$). Bernoulli liefert:

$$\rho g h = \frac{1}{2}\rho v_2^2 \implies v_2 = \sqrt{2 g h}$$

Die Ausflussgeschwindigkeit entspricht damit exakt der Endgeschwindigkeit eines freien Falls aus der Höhe $h$.

> [!warning] Prüfungsfalle: Luftdruck und Einheiten in Bernoulli
> Rechnen Sie die Dichte $\rho$ konsequent in $\text{kg}\,\text{m}^{-3}$ (Wasser: $1000\,\text{kg}\,\text{m}^{-3}$, nicht $1\,\text{g}\,\text{cm}^{-3}$!) und den Druck in $\text{Pa}$ ($1\,\text{hPa} = 100\,\text{Pa}$, $1\,\text{bar} = 10^5\,\text{Pa}$). Nur dann stimmen die Dimensionen aller drei Summanden überein.

---

## 4. Wechselstrom und Transformator

### 4.1 Sinusförmige Wechselgrössen: Scheitelwert vs. Effektivwert

Haushalts- und Energienetze arbeiten mit sinusförmigen Wechselspannungen und -strömen der Kreisfrequenz $\omega = 2\pi f$ (im europäischen Verbundnetz $f = 50\,\text{Hz}$, also $\omega \approx 314{,}2\,\text{rad}\,\text{s}^{-1}$):

$$u(t) = \hat{u} \sin(\omega t), \qquad i(t) = \hat{i} \sin(\omega t - \varphi)$$

Dabei sind $\hat{u}$ und $\hat{i}$ die **Scheitelwerte** (Amplituden), und $\varphi$ ist der **Phasenverschiebungswinkel** zwischen Spannung und Strom. Da der lineare zeitliche Mittelwert einer Sinusfunktion null ist, definiert man den **Effektivwert** (RMS = *Root Mean Square*) über die thermische Gleichwertigkeit an einem ohmschen Widerstand: Ein Wechselstrom mit Effektivwert $I_{\text{eff}}$ erzeugt im zeitlichen Mittel exakt dieselbe Wärmeleistung wie ein Gleichstrom der Stärke $I = I_{\text{eff}}$.

$$U_{\text{eff}} = \frac{\hat{u}}{\sqrt{2}} \approx 0{,}707\,\hat{u}, \qquad I_{\text{eff}} = \frac{\hat{i}}{\sqrt{2}} \approx 0{,}707\,\hat{i}$$

Im Schweizer Steckdosennetz beträgt die Nennspannung $U_{\text{eff}} = 230\,\text{V}$; die Spannungsspitze (Scheitelwert) erreicht daher $\hat{u} = 230\,\text{V} \cdot \sqrt{2} \approx 325\,\text{V}$!

### 4.2 Bauelemente im Wechselstromkreis

| Bauteil | Widerstand / Reaktanz | Phasenlage ($\varphi = \varphi_u - \varphi_i$) | Merkregel | Wirkleistung $P$ |
| :--- | :--- | :---: | :--- | :---: |
| Ohmscher Widerstand $R$ | $R$ (frequenzunabhängig) | $0^\circ$ ($0\,\text{rad}$) | $u$ und $i$ in Phase | $P = U_{\text{eff}} I_{\text{eff}}$ |
| Ideale Spule $L$ | $X_L = \omega L = 2\pi f L$ | $+90^\circ$ ($+\frac{\pi}{2}$) | Strom **eilt nach** | $P = 0$ (Blindleistung) |
| Idealer Kondensator $C$ | $X_C = \frac{1}{\omega C} = \frac{1}{2\pi f C}$ | $-90^\circ$ ($-\frac{\pi}{2}$) | Strom **eilt vor** | $P = 0$ (Blindleistung) |

> [!tip] Bewährte Merkhilfe für die Phasenverschiebung
> **«Induktivität: Strom kommt zu spät; Kondensator: Strom eilt vor.»**
> Noch kompakter auf Englisch: **ELI the ICE man** — bei $L$ führt $E$ (Spannung) vor $I$; bei $C$ führt $I$ vor $E$.

Bei einer **Serieschaltung** (Reihenschaltung) aus $R$, $L$ und $C$ müssen die Spannungen vektoriell (als Zeigerdiagramm) addiert werden, da sie phasenverschoben sind. Daraus folgt der **Scheinwiderstand (Impedanz)** $Z$:

$$Z = \sqrt{R^2 + (X_L - X_C)^2}, \qquad \tan\varphi = \frac{X_L - X_C}{R}$$

Im Spezialfall der **Resonanz** gilt $X_L = X_C$: Die Blindwiderstände heben sich vollständig auf, $Z$ wird minimal ($Z = R$), der Strom erreicht sein Maximum und $\varphi = 0$. Daraus ergibt sich die **Thomsonsche Resonanzfrequenz**:

$$\omega_0 L = \frac{1}{\omega_0 C} \implies f_0 = \frac{1}{2\pi\sqrt{L C}}$$

Die mittlere elektrische **Wirkleistung** im allgemeinen Wechselstromkreis beträgt:

$$P = U_{\text{eff}} \cdot I_{\text{eff}} \cdot \cos\varphi$$

Der Faktor $\cos\varphi$ heisst **Leistungsfaktor**.

### 4.3 Idealer und realer Transformator

Ein Transformator besteht aus einer Primärspule ($N_1$ Windungen) und einer Sekundärspule ($N_2$ Windungen) auf einem gemeinsamen geschlossenen Eisenkern. Er funktioniert **ausschliesslich mit Wechselspannung**, weil nur ein zeitlich veränderlicher magnetischer Fluss $\Phi(t)$ nach dem Induktionsgesetz eine Spannung in der Sekundärspule induziert.

#### Idealer Transformator (verlustfrei, $\eta = 1$)
Ohne Streuverluste, ohmsche Kupferverluste und Eisenverluste (Wirbelströme, Hysterese) gilt das **Übersetzungsverhältnis**:

$$\frac{U_2}{U_1} = \frac{N_2}{N_1}$$

Aus der Leistungserhaltung $P_1 = P_2 \implies U_1 I_1 = U_2 I_2$ folgt für die Ströme das **umgekehrte** Verhältnis:

$$\frac{I_1}{I_2} = \frac{N_2}{N_1} = \frac{U_2}{U_1}$$

*(Gilt exakt unter Last bei ohmschem Verbraucher; im Leerlauf nimmt der ideale Transformator $I_1 = 0$ auf.)*

#### Realer Transformator und Wirkungsgrad
In der Praxis treten vier Hauptverlustmechanismen auf:
1. **Kupferverluste** ($P_{\text{Cu}} = I^2 R$): Erwärmung der Wicklungsdrähte.
2. **Wirbelstromverluste**: Induzierte Kreisströme im Eisenkern (reduziert durch **laminierte**, gegeneinander isolierte Eisenbleche).
3. **Hystereseverluste**: Ummagnetisierungsarbeit im Kernmaterial (reduziert durch **weichmagnetische** Materialien mit schmaler Hystereseschleife).
4. **Streuverluste**: Nicht alle Feldlinien verlaufen vollständig durch die Sekundärspule.

Der Wirkungsgrad lautet:

$$\eta = \frac{P_2}{P_1} = \frac{U_2 I_2 \cos\varphi_2}{U_1 I_1 \cos\varphi_1} < 1$$

#### Energieübertragung über Hochspannungsleitungen
Eine Überlandleitung mit Leitungswiderstand $R_L$ überträgt die Nutzleistung $P = U \cdot I$. Der Strom beträgt daher $I = \frac{P}{U}$. Für die unerwünschte Verlustleistung in den Kabeln gilt:

$$P_{\text{Verlust}} = I^2 R_L = \left(\frac{P}{U}\right)^2 R_L = \frac{P^2 R_L}{U^2}$$

Wird die Übertragungsspannung $U$ mithilfe eines Transformators um den Faktor $10$ erhöht, sinkt die Verlustleistung auf ein **Hundertstel** ($\frac{1}{10^2} = 1\,\%$)!

> [!example] Durchgerechnetes Beispiel: Hochspannungsübertragung
> Ein Kraftwerk liefert $P = 20\,\text{MW}$ über eine Leitung mit $R_L = 5{,}0\,\Omega$. Vergleichen Sie den Leistungsverlust bei $U_1 = 20\,\text{kV}$ und $U_2 = 200\,\text{kV}$.
>
> **Lösung:**
> - Bei $U_1 = 20\,\text{kV}$: $I_1 = \frac{20 \times 10^6}{20 \times 10^3} = 1000\,\text{A} \implies P_{\text{Verl},1} = 1000^2 \cdot 5{,}0 = 5{,}0\,\text{MW}$ ($25\,\%$ Verlust!).
> - Bei $U_2 = 200\,\text{kV}$: $I_2 = 100\,\text{A} \implies P_{\text{Verl},2} = 100^2 \cdot 5{,}0 = 50\,\text{kW}$ ($0{,}25\,\%$ Verlust).

---

## 5. Quantenphysik: Rechendrills und Konzepte

### 5.1 Lichtquanten und äusserer Photoeffekt

Elektromagnetische Strahlung der Frequenz $f$ (bzw. Wellenlänge $\lambda = c/f$) tauscht Energie in diskreten Paketen (**Photonen**) aus:

$$E_{\text{ph}} = h f = \frac{h c}{\lambda}$$

mit dem Planckschen Wirkungsquantum $h = 6{,}626 \times 10^{-34}\,\text{J}\,\text{s}$ und der Lichtgeschwindigkeit $c = 2{,}998 \times 10^8\,\text{m}\,\text{s}^{-1}$. Da die Energien sehr klein sind, verwendet man in der Atom- und Quantenphysik meist das **Elektronenvolt** ($\text{eV}$):

$$1\,\text{eV} = 1{,}602 \times 10^{-19}\,\text{J}, \qquad h \approx 4{,}136 \times 10^{-15}\,\text{eV}\,\text{s}, \qquad h c \approx 1240\,\text{eV}\,\text{nm}$$

Die Kombination $hc \approx 1240\,\text{eV}\,\text{nm}$ ist für die Passerelle-Prüfung Gold wert: Für Licht der Wellenlänge $\lambda = 400\,\text{nm}$ erhält man im Kopf $E_{\text{ph}} = 1240/400 = 3{,}10\,\text{eV}$.

Beim **äusseren Photoeffekt** schlägt ein Photon ein Elektron aus einer Metalloberfläche heraus, sofern seine Energie mindestens die materialabhängige **Austrittsarbeit** $W_A$ aufbringt. Die **Einstein-Gleichung** beschreibt die Energiebilanz:

$$E_{\text{kin,max}} = h f - W_A = \frac{h c}{\lambda} - W_A$$

```mermaid
flowchart LR
    Ph["Photon (E = h·f)"] --> Met["Metalloberfläche (Austrittsarbeit W_A)"]
    Met -->|h·f ≥ W_A| El["Photoelektron (E_kin,max = h·f - W_A)"]
    Met -->|h·f < W_A| No["Kein Photoeffekt (unabhängig von Intensität!)"]
    El --> Geg["Gegenfeldspannung U_G: e·U_G = E_kin,max"]
```

Aus der Einstein-Gleichung folgen drei zentrale Prüfungsfakten:
1. **Grenzfrequenz und Grenzwellenlänge:** Für $E_{\text{kin,max}} = 0$ ergibt sich $f_g = \frac{W_A}{h}$ bzw. $\lambda_g = \frac{h c}{W_A}$.
2. **Gegenspannungsmethode:** Legt man eine verzögernde Spannung $U_G$ an, sodass der Photostrom gerade auf null abfällt, gilt:
   $$e U_G = E_{\text{kin,max}} = h f - W_A \implies U_G(f) = \frac{h}{e} f - \frac{W_A}{e}$$
   Im $U_G$-$f$-Diagramm entsteht eine Gerade mit der universellen (materialunabhängigen!) Steigung $\frac{h}{e}$ und dem $y$-Achsenabschnitt $-\frac{W_A}{e}$.
3. **Rolle der Lichtintensität:** Eine höhere Intensität bedeutet *mehr Photonen pro Sekunde* (höherer Photostrom), aber **keine** höhere Energie pro Photon — die maximale kinetische Energie $E_{\text{kin,max}}$ bleibt daher unverändert.

### 5.2 Materiewellen (de Broglie) und Elektronenbeugung

Nach Louis de Broglie besitzt jedes Teilchen mit Impuls $p = m v$ (nichtrelativistisch) eine **Wellenlänge**:

$$\lambda_{\text{dB}} = \frac{h}{p} = \frac{h}{m v}$$

Werden Elektronen der Masse $m_e = 9{,}109 \times 10^{-31}\,\text{kg}$ und Elementarladung $e = 1{,}602 \times 10^{-19}\,\text{C}$ aus der Ruhe durch eine Beschleunigungsspannung $U_B$ beschleunigt, gilt $E_{\text{kin}} = e U_B = \frac{p^2}{2 m_e}$, also $p = \sqrt{2 m_e e U_B}$. Eingesetzt in die de-Broglie-Beziehung folgt die häufig benötigte Formel:

$$\lambda_{\text{dB}} = \frac{h}{\sqrt{2 m_e e U_B}} \approx \frac{1{,}226\,\text{nm}}{\sqrt{U_B\,/\,\text{V}}}$$

*(Diese nichtrelativistische Formel gilt gut für $U_B \lesssim 50\,\text{kV}$.)*

In der **Elektronenbeugungsröhre** treffen Elektronen auf eine dünne Graphitfolie (polykristallines Gitter mit Netzebenenabstand $d$, z. B. $d_1 = 213\,\text{pm}$ und $d_2 = 123\,\text{pm}$). Aufgrund der Wellennatur entstehen konzentrische **Interferenzringe** auf dem Leuchtschirm, deren Winkel $\theta$ die **Bragg-Bedingung** erfüllen:

$$n \lambda = 2 d \sin\theta \qquad (n = 1, 2, 3, \dots)$$

Für kleine Winkel ($\sin\theta \approx \tan\theta \approx \frac{R}{2L}$, wobei $R$ der Ringradius und $L$ der Abstand Folie–Schirm ist) lässt sich daraus $\lambda$ experimentell bestimmen und mit dem de-Broglie-Wert vergleichen.

### 5.3 Heisenbergsche Unschärferelation

Ein Quantenobjekt lässt sich nicht gleichzeitig beliebig scharf orten und mit beliebig scharfem Impuls beschreiben. Diese Grenze ist **prinzipieller Natur** und kein blosser Messfehler. Die **Heisenbergsche Unschärferelation** lautet:

$$\Delta x \cdot \Delta p_x \ge \frac{\hbar}{2} = \frac{h}{4\pi}$$

*(In vielen Schul- und Übersichtsdarstellungen wird als Grössenordnungsabschätzung auch $\Delta x \cdot \Delta p_x \approx h$ oder $\ge \frac{h}{2\pi}$ verwendet — beachten Sie in der Prüfung stets, welche Form im jeweiligen Aufgabenkontext oder in der Formelsammlung steht!)*

Analog gilt für Energie und Zeit:

$$\Delta E \cdot \Delta t \ge \frac{\hbar}{2}$$

Aus der Orts-Impuls-Unschärfe folgt direkt, weshalb Elektronen nicht im Atomkern ($r \approx 10^{-15}\,\text{m}$) eingesperrt sein können: Eine so starke Lokalisierung erzwänge eine enorme Impulsunsicherheit und damit eine kinetische Energie im Bereich vieler $\text{MeV}$, was die elektrische Bindungsenergie um Grössenordnungen übersteigt.

> [!warning] Prüfungsfalle: $\text{eV}$ vs. Joule!
> Beim Einsetzen in $E_{\text{kin}} = \frac{p^2}{2m}$, $v = \sqrt{\frac{2E}{m}}$ oder $\lambda = \frac{h}{p}$ müssen Energien **immer** in Joule ($\text{J}$), Massen in $\text{kg}$ und $h$ in $\text{J}\,\text{s}$ umgerechnet werden. Ein Vergessen des Faktors $1{,}602 \times 10^{-19}$ führt zu völlig unphysikalischen Geschwindigkeiten jenseits der Lichtgeschwindigkeit.

---

## Übungsaufgaben

Die folgenden 14 Aufgaben sind progressiv aufgebaut: **Leicht** (Aufgaben 1–4), **Mittel** (Aufgaben 5–9) und **Prüfungsniveau** (Aufgaben 10–14).

> [!question] Aufgabe 1 (Leicht — Kreisbewegung Kinematik)
> Ein Rotor einer Laborzentrifuge hat einen Radius von $r = 15\,\text{cm}$ und läuft mit einer Drehzahl von $n = 3000\,\text{min}^{-1}$. Berechnen Sie die Frequenz $f$, die Winkelgeschwindigkeit $\omega$, die Bahngeschwindigkeit $v$ und die Zentripetalbeschleunigung $a_z$ am Rand (auch als Vielfaches von $g$).

> [!success]- Lösung anzeigen
> - Frequenz: $f = \frac{3000}{60\,\text{s}} = 50\,\text{Hz}$.
> - Winkelgeschwindigkeit: $\omega = 2\pi f = 2\pi \cdot 50\,\text{s}^{-1} \approx 314{,}2\,\text{rad}\,\text{s}^{-1}$.
> - Bahngeschwindigkeit: $v = \omega r = 314{,}2\,\text{s}^{-1} \cdot 0{,}15\,\text{m} \approx 47{,}1\,\text{m}\,\text{s}^{-1}$.
> - Zentripetalbeschleunigung: $a_z = \omega^2 r = (314{,}2)^2 \cdot 0{,}15 \approx 1{,}48 \times 10^4\,\text{m}\,\text{s}^{-2} \approx 1510\,g$.

> [!question] Aufgabe 2 (Leicht — Gravitation / Kepler III)
> Ein hypothetischer Exoplanet umkreist seinen Stern in einem Abstand, der genau das Vierfache des Erdbahnabstands beträgt ($r_P = 4\,\text{AE}$). Der Stern habe dieselbe Masse wie die Sonne. Berechnen Sie die Umlaufzeit des Exoplaneten in Erdenjahren.

> [!success]- Lösung anzeigen
> Nach dem dritten Keplerschen Gesetz gilt:
> $$\left(\frac{T_P}{T_E}\right)^2 = \left(\frac{r_P}{r_E}\right)^3 = 4^3 = 64 \implies \frac{T_P}{T_E} = \sqrt{64} = 8$$
> Der Exoplanet benötigt genau $T_P = 8\,\text{Jahre}$ für einen Umlauf.

> [!question] Aufgabe 3 (Leicht — Hydrostatik / Schweredruck)
> Wie hoch ist der absolute Druck $p$ in $35\,\text{m}$ Tiefe im Süsswasser ($\rho = 1000\,\text{kg}\,\text{m}^{-3}$), wenn der Luftdruck an der Wasseroberfläche $p_0 = 1{,}01\,\text{bar}$ beträgt?

> [!success]- Lösung anzeigen
> $$p = p_0 + \rho g h = 1{,}01 \times 10^5\,\text{Pa} + 1000\,\text{kg}\,\text{m}^{-3} \cdot 9{,}81\,\text{m}\,\text{s}^{-2} \cdot 35\,\text{m}$$
> $$p = 1{,}01 \times 10^5\,\text{Pa} + 3{,}434 \times 10^5\,\text{Pa} = 4{,}44 \times 10^5\,\text{Pa} = 4{,}44\,\text{bar}$$

> [!question] Aufgabe 4 (Leicht — Photoeffekt Grundlagen)
> Eine Kaliumoberfläche hat eine Austrittsarbeit von $W_A = 2{,}25\,\text{eV}$. Berechnen Sie die Grenzwellenlänge $\lambda_g$ und entscheiden Sie, ob grünes Licht der Wellenlänge $\lambda = 520\,\text{nm}$ Photoelektronen herauslösen kann.

> [!success]- Lösung anzeigen
> - Grenzwellenlänge: $\lambda_g = \frac{h c}{W_A} \approx \frac{1240\,\text{eV}\,\text{nm}}{2{,}25\,\text{eV}} \approx 551\,\text{nm}$.
> - Exakt mit SI-Einheiten: $\lambda_g = \frac{6{,}626 \times 10^{-34} \cdot 2{,}998 \times 10^8}{2{,}25 \cdot 1{,}602 \times 10^{-19}} \approx 5{,}51 \times 10^{-7}\,\text{m} = 551\,\text{nm}$.
> - Da $\lambda = 520\,\text{nm} < \lambda_g = 551\,\text{nm}$, ist die Photonenenergie ($E_{\text{ph}} \approx 2{,}38\,\text{eV}$) grösser als $W_A$. Es werden Photoelektronen mit $E_{\text{kin,max}} \approx 0{,}13\,\text{eV}$ herausgelöst.

> [!question] Aufgabe 5 (Mittel — Konisches Pendel)
> Ein konisches Pendel besteht aus einer Kugel der Masse $m = 200\,\text{g}$ an einer Schnur der Länge $L = 80\,\text{cm}$. Es rotiert mit konstanter Winkelgeschwindigkeit so, dass die Schnur einen Winkel $\theta = 35^\circ$ zur Vertikalen bildet. Berechnen Sie die Seilkraft $F_S$, die Umlaufzeit $T$ und die Bahngeschwindigkeit $v$.

> [!success]- Lösung anzeigen
> - Vertikales Gleichgewicht: $F_S \cos\theta = m g \implies F_S = \frac{0{,}200 \cdot 9{,}81}{\cos 35^\circ} \approx 2{,}40\,\text{N}$.
> - Umlaufzeit: $T = 2\pi\sqrt{\frac{L \cos\theta}{g}} = 2\pi\sqrt{\frac{0{,}80 \cdot \cos 35^\circ}{9{,}81}} \approx 1{,}62\,\text{s}$.
> - Kreisradius: $r = L \sin 35^\circ \approx 0{,}459\,\text{m}$.
> - Bahngeschwindigkeit: $v = \frac{2\pi r}{T} = \frac{2\pi \cdot 0{,}459}{1{,}62} \approx 1{,}78\,\text{m}\,\text{s}^{-1}$.

> [!question] Aufgabe 6 (Mittel — Satellit in tiefer Erdumlaufbahn)
> Ein Beobachtungssatellit kreist in einer Höhe $h = 500\,\text{km}$ über der Erdoberfläche ($R_E = 6371\,\text{km}$, $M_E = 5{,}972 \times 10^{24}\,\text{kg}$). Berechnen Sie seine Bahngeschwindigkeit $v_K$, seine Umlaufzeit $T$ in Minuten sowie die dort herrschende Gravitationsfeldstärke $g(h)$.

> [!success]- Lösung anzeigen
> - Bahnradius: $r = R_E + h = 6{,}871 \times 10^6\,\text{m}$.
> - Bahngeschwindigkeit: $v_K = \sqrt{\frac{G M_E}{r}} = \sqrt{\frac{6{,}674 \times 10^{-11} \cdot 5{,}972 \times 10^{24}}{6{,}871 \times 10^6}} \approx 7{,}62 \times 10^3\,\text{m}\,\text{s}^{-1}$.
> - Umlaufzeit: $T = \frac{2\pi r}{v_K} = \frac{2\pi \cdot 6{,}871 \times 10^6}{7{,}616 \times 10^3} \approx 5668\,\text{s} \approx 94{,}5\,\text{min}$.
> - Gravitationsfeldstärke: $g(h) = \frac{G M_E}{r^2} \approx 8{,}44\,\text{m}\,\text{s}^{-2}$ (rund $86\,\%$ des Bodenwerts — Astronauten sind nicht wegen fehlender Schwerkraft schwerelos, sondern wegen des dauerhaften freien Falls!).

> [!question] Aufgabe 7 (Mittel — Auftrieb & Archimedisches Prinzip)
> Ein Metallstück wiegt in Luft $F_G = 14{,}7\,\text{N}$. Taucht man es vollständig in Wasser ($\rho_W = 1000\,\text{kg}\,\text{m}^{-3}$), zeigt der Kraftmesser nur noch $F' = 12{,}8\,\text{N}$ an. Berechnen Sie das Volumen und die Dichte des Metallstücks.

> [!success]- Lösung anzeigen
> - Auftriebskraft: $F_A = F_G - F' = 14{,}7\,\text{N} - 12{,}8\,\text{N} = 1{,}9\,\text{N}$.
> - Volumen: $V = \frac{F_A}{\rho_W g} = \frac{1{,}9}{1000 \cdot 9{,}81} \approx 1{,}94 \times 10^{-4}\,\text{m}^3$ ($194\,\text{cm}^3$).
> - Masse: $m = \frac{F_G}{g} = \frac{14{,}7}{9{,}81} \approx 1{,}50\,\text{kg}$.
> - Dichte: $\rho_K = \frac{m}{V} = \frac{1{,}50}{1{,}94 \times 10^{-4}} \approx 7{,}73 \times 10^3\,\text{kg}\,\text{m}^{-3}$ (typisch für Stahl/Eisen).

> [!question] Aufgabe 8 (Mittel — Wechselstrom: Spule & Kondensator)
> An einer Wechselspannungsquelle ($U_{\text{eff}} = 230\,\text{V}$, $f = 50\,\text{Hz}$) liegt eine Serieschaltung aus $R = 40\,\Omega$, $L = 0{,}15\,\text{H}$ und $C = 50\,\mu\text{F}$. Berechnen Sie $X_L$, $X_C$, die Impedanz $Z$, die Effektivstromstärke $I_{\text{eff}}$, den Phasenwinkel $\varphi$ sowie die Wirkleistung $P$.

> [!success]- Lösung anzeigen
> - $\omega = 2\pi \cdot 50 \approx 314{,}16\,\text{rad}\,\text{s}^{-1}$.
> - $X_L = \omega L = 314{,}16 \cdot 0{,}15 \approx 47{,}1\,\Omega$.
> - $X_C = \frac{1}{\omega C} = \frac{1}{314{,}16 \cdot 50 \times 10^{-6}} \approx 63{,}7\,\Omega$.
> - $Z = \sqrt{R^2 + (X_L - X_C)^2} = \sqrt{40^2 + (47{,}1 - 63{,}7)^2} = \sqrt{1600 + 275{,}6} \approx 43{,}3\,\Omega$.
> - $I_{\text{eff}} = \frac{U_{\text{eff}}}{Z} = \frac{230}{43{,}3} \approx 5{,}31\,\text{A}$.
> - $\tan\varphi = \frac{X_L - X_C}{R} = \frac{-16{,}6}{40} = -0{,}415 \implies \varphi \approx -22{,}5^\circ$ (kapazitiv, Strom eilt vor).
> - Wirkleistung: $P = U_{\text{eff}} I_{\text{eff}} \cos\varphi = 230 \cdot 5{,}31 \cdot \cos(-22{,}5^\circ) \approx 1128\,\text{W}$ (Probe: $I_{\text{eff}}^2 R = 5{,}31^2 \cdot 40 \approx 1128\,\text{W}$).

> [!question] Aufgabe 9 (Mittel — de-Broglie-Wellenlänge)
> Elektronen werden aus der Ruhe durch eine Spannung $U_B = 4{,}0\,\text{kV}$ beschleunigt. Berechnen Sie ihre Endgeschwindigkeit $v$ (nichtrelativistisch) und ihre de-Broglie-Wellenlänge $\lambda_{\text{dB}}$.

> [!success]- Lösung anzeigen
> - Geschwindigkeit: $v = \sqrt{\frac{2 e U_B}{m_e}} = \sqrt{\frac{2 \cdot 1{,}602 \times 10^{-19} \cdot 4000}{9{,}109 \times 10^{-31}}} \approx 3{,}75 \times 10^7\,\text{m}\,\text{s}^{-1}$ ($0{,}125\,c$, nichtrelativistische Näherung ist noch brauchbar).
> - Wellenlänge: $\lambda_{\text{dB}} = \frac{h}{m_e v} = \frac{6{,}626 \times 10^{-34}}{9{,}109 \times 10^{-31} \cdot 3{,}75 \times 10^7} \approx 1{,}94 \times 10^{-11}\,\text{m} = 19{,}4\,\text{pm}$.
> *(Kontrolle über Schnellformel: $\frac{1{,}226\,\text{nm}}{\sqrt{4000}} = 0{,}0194\,\text{nm} = 19{,}4\,\text{pm}$.)*

> [!question] Aufgabe 10 (Prüfungsniveau — Looping & Normalkraft)
> Eine Kugel der Masse $m = 0{,}50\,\text{kg}$ rollt (vereinfacht als Massenpunkt, reibungsfrei) aus der Höhe $h = 3{,}2\,r$ in einen vertikalen Looping mit Radius $r = 0{,}80\,\text{m}$.
> a) Berechnen Sie die Normalkraft $F_N$ im höchsten Punkt des Loopings.
> b) Berechnen Sie die Normalkraft $F_N$ im tiefsten Punkt des Loopings.
> c) Ab welcher Starthöhe $h_{\min}$ hebt die Kugel im Scheitelpunkt gerade noch nicht ab?

> [!success]- Lösung anzeigen
> a) Energiesatz zwischen Start und Scheitelpunkt ($h_{\text{oben}} = 2r$):
> $$m g (3{,}2\,r) = m g (2r) + \frac{1}{2} m v_{\text{oben}}^2 \implies v_{\text{oben}}^2 = 2{,}4\,g r$$
> Kräftegleichgewicht oben:
> $$F_{N,\text{oben}} = \frac{m v_{\text{oben}}^2}{r} - m g = 2{,}4\,m g - m g = 1{,}4\,m g = 1{,}4 \cdot 0{,}50 \cdot 9{,}81 \approx 6{,}87\,\text{N}$$
> b) Energiesatz zwischen Start und tiefstem Punkt ($h_{\text{unten}} = 0$):
> $$m g (3{,}2\,r) = \frac{1}{2} m v_{\text{unten}}^2 \implies v_{\text{unten}}^2 = 6{,}4\,g r$$
> Kräftegleichgewicht unten:
> $$F_{N,\text{unten}} = \frac{m v_{\text{unten}}^2}{r} + m g = 7{,}4\,m g = 7{,}4 \cdot 0{,}50 \cdot 9{,}81 \approx 36{,}3\,\text{N}$$
> c) Bedingung $F_{N,\text{oben}} = 0 \implies v_{\text{oben}}^2 = g r \implies h_{\min} = 2r + \frac{1}{2}r = 2{,}5\,r = 2{,}0\,\text{m}$.

> [!question] Aufgabe 11 (Prüfungsniveau — Fluchtgeschwindigkeit & Bahnenergie)
> Eine Raumsonde der Masse $m = 800\,\text{kg}$ befindet sich auf einer kreisförmigen Erdumlaufbahn in $h = 1000\,\text{km}$ Höhe ($R_E = 6371\,\text{km}$, $M_E = 5{,}972 \times 10^{24}\,\text{kg}$). Berechnen Sie:
> a) die gesamte mechanische Energie $E_{\text{ges}}$ der Sonde auf dieser Umlaufbahn,
> b) die minimale Zusatzenergie $\Delta E$, die die Triebwerke zuführen müssen, damit die Sonde das Schwerefeld der Erde vollständig verlassen kann.

> [!success]- Lösung anzeigen
> Bahnradius: $r = R_E + h = 7{,}371 \times 10^6\,\text{m}$.
> a) Für eine Kreisbahn gilt:
> $$E_{\text{ges}} = -\frac{G M_E m}{2 r} = -\frac{6{,}674 \times 10^{-11} \cdot 5{,}972 \times 10^{24} \cdot 800}{2 \cdot 7{,}371 \times 10^6} \approx -2{,}16 \times 10^{10}\,\text{J} = -21{,}6\,\text{GJ}$$
> b) Für die vollständige Flucht ins Unendliche muss $E_{\text{ges}}' = 0$ erreicht werden. Die nötige Zusatzenergie beträgt daher:
> $$\Delta E = 0 - E_{\text{ges}} = +21{,}6\,\text{GJ}$$

> [!question] Aufgabe 12 (Prüfungsniveau — Venturi-Rohr)
> Durch ein horizontales Venturi-Rohr strömt Wasser ($\rho = 1000\,\text{kg}\,\text{m}^{-3}$). Der weite Abschnitt hat den Durchmesser $d_1 = 8{,}0\,\text{cm}$, die Engstelle $d_2 = 4{,}0\,\text{cm}$. Ein Differenzdruckmanometer misst zwischen weitem Teil und Engstelle $\Delta p = p_1 - p_2 = 12{,}0\,\text{kPa}$. Berechnen Sie $v_1$, $v_2$ und den Volumenstrom $I_V$ in $\text{L}\,\text{s}^{-1}$.

> [!success]- Lösung anzeigen
> Flächenverhältnis: $\frac{A_1}{A_2} = \left(\frac{d_1}{d_2}\right)^2 = \left(\frac{8}{4}\right)^2 = 4 \implies v_2 = 4 v_1$.
> Bernoulli (horizontal):
> $$\Delta p = \frac{1}{2}\rho (v_2^2 - v_1^2) = \frac{1}{2}\rho (16 v_1^2 - v_1^2) = \frac{15}{2}\rho v_1^2$$
> Auflösen nach $v_1$:
> $$v_1 = \sqrt{\frac{2 \Delta p}{15 \rho}} = \sqrt{\frac{2 \cdot 12\,000}{15 \cdot 1000}} = \sqrt{1{,}6} \approx 1{,}265\,\text{m}\,\text{s}^{-1}$$
> Damit ist $v_2 = 4 v_1 \approx 5{,}06\,\text{m}\,\text{s}^{-1}$.
> Volumenstrom:
> $$I_V = A_1 v_1 = \pi \left(\frac{0{,}08}{2}\right)^2 \cdot 1{,}265 \approx 6{,}36 \times 10^{-3}\,\text{m}^3\,\text{s}^{-1} = 6{,}36\,\text{L}\,\text{s}^{-1}$$

> [!question] Aufgabe 13 (Prüfungsniveau — Realer Transformator & Übertragung)
> Ein Transformator wandelt $U_1 = 230\,\text{V}$ auf $U_2 = 12\,\text{V}$ herunter. Die Primärspule hat $N_1 = 1150$ Windungen. Bei einer ohmschen Last liefert er sekundärseitig $I_2 = 4{,}5\,\text{A}$, während primärseitig $I_1 = 0{,}28\,\text{A}$ gemessen werden.
> a) Wie viele Windungen $N_2$ hätte ein idealer Transformator?
> b) Berechnen Sie den Wirkungsgrad $\eta$ und die Verlustleistung $P_V$ des realen Transformators.

> [!success]- Lösung anzeigen
> a) Ideales Windungsverhältnis:
> $$N_2 = N_1 \cdot \frac{U_2}{U_1} = 1150 \cdot \frac{12}{230} = 60\,\text{Windungen}$$
> b) Bei ohmscher Last ($\cos\varphi \approx 1$):
> - Eingangsleistung: $P_1 = U_1 I_1 = 230 \cdot 0{,}28 = 64{,}4\,\text{W}$.
> - Ausgangsleistung: $P_2 = U_2 I_2 = 12 \cdot 4{,}5 = 54{,}0\,\text{W}$.
> - Wirkungsgrad: $\eta = \frac{P_2}{P_1} = \frac{54{,}0}{64{,}4} \approx 0{,}839 = 83{,}9\,\%$.
> - Verlustleistung: $P_V = P_1 - P_2 = 10{,}4\,\text{W}$.

> [!question] Aufgabe 14 (Prüfungsniveau — Photoeffekt & Heisenberg)
> a) Bei der Untersuchung des Photoeffekts an einer unbekannten Metallplatte misst man bei $\lambda_1 = 300\,\text{nm}$ eine Gegenspannung $U_{G,1} = 1{,}85\,\text{V}$. Bestimmen Sie die Austrittsarbeit $W_A$ in $\text{eV}$ sowie die Gegenspannung $U_{G,2}$ bei $\lambda_2 = 420\,\text{nm}$.
> b) Ein Elektron wird in einer eindimensionalen Potentialbox der Breite $\Delta x = 0{,}10\,\text{nm}$ (typische Atomgrösse) lokalisiert. Schätzen Sie mit der Heisenbergschen Unschärferelation $\Delta x \cdot \Delta p_x \ge \frac{\hbar}{2}$ die minimale Impulsunschärfe $\Delta p_x$ und die daraus resultierende minimale kinetische Energie in $\text{eV}$ ab.

> [!success]- Lösung anzeigen
> a) Photonenenergie bei $\lambda_1 = 300\,\text{nm}$: $E_1 = \frac{1240\,\text{eV}\,\text{nm}}{300\,\text{nm}} \approx 4{,}13\,\text{eV}$.
> Aus $e U_{G,1} = E_1 - W_A$ folgt:
> $$W_A = 4{,}13\,\text{eV} - 1{,}85\,\text{eV} = 2{,}28\,\text{eV}$$
> Photonenenergie bei $\lambda_2 = 420\,\text{nm}$: $E_2 = \frac{1240}{420} \approx 2{,}95\,\text{eV}$.
> $$e U_{G,2} = 2{,}95\,\text{eV} - 2{,}28\,\text{eV} = 0{,}67\,\text{eV} \implies U_{G,2} = 0{,}67\,\text{V}$$
> b) Mit $\hbar = \frac{h}{2\pi} \approx 1{,}055 \times 10^{-34}\,\text{J}\,\text{s}$ und $\Delta x = 1{,}0 \times 10^{-10}\,\text{m}$:
> $$\Delta p_x \ge \frac{\hbar}{2\,\Delta x} = \frac{1{,}055 \times 10^{-34}}{2 \cdot 1{,}0 \times 10^{-10}} \approx 5{,}27 \times 10^{-25}\,\text{kg}\,\text{m}\,\text{s}^{-1}$$
> Minimale kinetische Energie (mit $p_{\min} \approx \Delta p_x$):
> $$E_{\text{kin,min}} \approx \frac{(\Delta p_x)^2}{2 m_e} = \frac{(5{,}27 \times 10^{-25})^2}{2 \cdot 9{,}109 \times 10^{-31}} \approx 1{,}53 \times 10^{-19}\,\text{J} \approx 0{,}95\,\text{eV}$$

---

## Active Recall (Selbsttest)

#flashcards

**Wie lauten die Beziehungen zwischen Bahngeschwindigkeit $v$, Winkelgeschwindigkeit $\omega$, Frequenz $f$, Umlaufzeit $T$ und Radius $r$?** :: $v = \omega r = 2\pi r f = \frac{2\pi r}{T}$ und $\omega = 2\pi f = \frac{2\pi}{T}$.
**Warum darf die Zentripetalkraft $F_z$ im Freikörperbild nicht zusätzlich zu realen Kräften eingezeichnet werden?** :: Weil $F_z = \frac{mv^2}{r}$ keine eigene Wechselwirkungskraft ist, sondern die resultierende Summe der radial nach innen wirkenden realen Kräfte.
**Wie lautet die Formel für den idealen Überhöhungswinkel $\alpha$ einer Kurve (ohne seitliche Reibung)?** :: $\tan\alpha = \frac{v^2}{r g}$.
**Welche Mindestgeschwindigkeit und minimale Starthöhe gelten für den reibungsfreien vertikalen Looping mit Radius $r$?** :: Im Scheitelpunkt $v_{\text{oben,min}} = \sqrt{gr}$ und als Starthöhe über dem tiefsten Punkt $h_{\min} = 2{,}5\,r$.
**Wie lautet die Umlaufzeit eines konischen Pendels der Fadenlänge $L$ und Auslenkung $\theta$?** :: $T = 2\pi\sqrt{\frac{L \cos\theta}{g}}$ (stets kleiner als beim mathematischen Pendel gleicher Länge).
**Welcher Erhaltungssatz steckt hinter dem zweiten Keplerschen Gesetz (Flächensatz)?** :: Die Drehimpulserhaltung ($L = m r v_\perp = \text{const.}$).
**Wie lautet das dritte Keplersche Gesetz für einen Satelliten im Abstand $r$ um eine Zentralmasse $M$?** :: $\frac{T^2}{r^3} = \frac{4\pi^2}{G M} = \text{const.}$
**Welche drei Bedingungen muss ein geostationärer Satellit erfüllen?** :: Bahnebene in der Äquatorebene, gleicher Drehsinn wie die Erde (West→Ost) und Umlaufzeit gleich einem siderischen Tag ($T \approx 86\,164\,\text{s}$, $h \approx 35\,790\,\text{km}$).
**Wie lautet die Beziehung zwischen Fluchtgeschwindigkeit $v_F$ und Kreisbahngeschwindigkeit $v_K$ am selben Radius?** :: $v_F = \sqrt{2}\,v_K = \sqrt{\frac{2GM}{r}}$.
**Warum ist die Gesamtenergie eines Satelliten auf einer geschlossenen Kreisbahn immer negativ?** :: Weil $E_{\text{pot}} = -\frac{GMm}{r}$ betragsmässig doppelt so gross ist wie $E_{\text{kin}} = +\frac{GMm}{2r}$, sodass $E_{\text{ges}} = -\frac{GMm}{2r} < 0$ (gebundener Zustand).
**Wie lautet die Bernoulli-Gleichung für ein ideales, inkompressibles Fluid?** :: $p + \rho g h + \frac{1}{2}\rho v^2 = \text{const.}$ entlang einer Stromlinie.
**Was besagt das Torricelli-Ausflussgesetz?** :: Die Ausflussgeschwindigkeit aus einer kleinen Öffnung in der Tiefe $h$ unter dem offenen Spiegel beträgt $v = \sqrt{2 g h}$.
**Wie rechnet man Scheitelwert $\hat{u}$ und Effektivwert $U_{\text{eff}}$ einer sinusförmigen Wechselspannung ineinander um?** :: $U_{\text{eff}} = \frac{\hat{u}}{\sqrt{2}}$ bzw. $\hat{u} = U_{\text{eff}} \cdot \sqrt{2}$ (bei $230\,\text{V}_{\text{eff}}$ gilt $\hat{u} \approx 325\,\text{V}$).
**Wie lauten der induktive Blindwiderstand $X_L$, der kapazitive Blindwiderstand $X_C$ und ihre Phasenverschiebung?** :: $X_L = \omega L$ (Strom eilt $90^\circ$ nach); $X_C = \frac{1}{\omega C}$ (Strom eilt $90^\circ$ vor).
**Wie lautet die Thomsonsche Resonanzfrequenz eines RLC-Schwingkreises?** :: $f_0 = \frac{1}{2\pi\sqrt{L C}}$ (bei $X_L = X_C$).
**Warum verwendet man zur elektrischen Fernübertragung Hochspannung?** :: Weil bei gleicher Nutzleistung $P = UI$ die Leitungsverluste $P_V = I^2 R_L = \frac{P^2 R_L}{U^2}$ quadratisch mit steigender Spannung sinken.
**Welche Massnahmen reduzieren Wirbelstrom- und Hystereseverluste im Eisenkern eines Transformators?** :: Wirbelströme: laminierte (gegeneinander isolierte) Eisenbleche; Hysterese: weichmagnetischer Kern mit schmaler Hystereseschleife.
**Wie lautet die Einstein-Gleichung für den äusseren Photoeffekt inklusive Gegenspannung $U_G$?** :: $e U_G = E_{\text{kin,max}} = h f - W_A = \frac{h c}{\lambda} - W_A$.
**Warum erhöht eine Steigerung der Lichtintensität beim Photoeffekt nicht die maximale Energie der Photoelektronen?** :: Mehr Intensität liefert nur mehr Photonen pro Sekunde (grösserer Photostrom), aber jedes einzelne Photon behält die Energie $E = hf$.
**Wie lautet die de-Broglie-Wellenlänge eines durch $U_B$ beschleunigten Elektrons?** :: $\lambda_{\text{dB}} = \frac{h}{p} = \frac{h}{\sqrt{2 m_e e U_B}} \approx \frac{1{,}226\,\text{nm}}{\sqrt{U_B/\text{V}}}$.
**Wie lautet die Heisenbergsche Orts-Impuls-Unschärferelation?** :: $\Delta x \cdot \Delta p_x \ge \frac{\hbar}{2} = \frac{h}{4\pi}$ (prinzipielle Quantengrenze, kein Messfehler).
