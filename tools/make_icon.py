# Draws the DockCast icon (original design: a screen with a play arrow) at several sizes.
import sys
from PIL import Image, ImageDraw
out_png, out_ico = sys.argv[1], sys.argv[2]
S = 1024
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
d = ImageDraw.Draw(img)
# background tile with a soft vertical gradient
grad = Image.new("RGBA", (S, S))
gd = ImageDraw.Draw(grad)
for y in range(S):
    t = y / S
    c = (int(24 - 8*t), int(31 - 10*t), int(40 - 12*t), 255)
    gd.line([(0, y), (S, y)], fill=c)
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle([0, 0, S-1, S-1], radius=230, fill=255)
img.paste(grad, (0, 0), mask)
accent = (52, 214, 176, 255)
# screen
d.rounded_rectangle([176, 224, 848, 672], radius=80, outline=accent, width=64)
# stand
d.rounded_rectangle([368, 784, 656, 848], radius=32, fill=accent)
d.rectangle([480, 672, 544, 790], fill=accent)
# play arrow
d.polygon([(440, 352), (440, 544), (616, 448)], fill=(233, 237, 242, 255))
img.resize((256, 256), Image.LANCZOS).save(out_png)
img.save(out_ico, sizes=[(16,16),(24,24),(32,32),(48,48),(64,64),(128,128)], bitmap_format="bmp")
img.save(out_ico.replace(".ico", "-256.ico"), sizes=[(256,256)])
print("ok")
