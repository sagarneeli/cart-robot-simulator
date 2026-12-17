# Demo guide

A two-minute tour of the [live app](https://cart-robot-simulator.vercel.app). No sign-up.

## Store (about a minute)

1. Open the app. Within two seconds a shopper starts walking and the cart follows.
2. Watch the status at the top left: following, how far the cart is from the shopper, and which driver is driving.
3. Take over the shopper with the arrow keys or WASD, or the stick on a touch screen. Walk behind a shelf and watch the cart lose sight of you, search, then find you again.
4. Type **stay closer** or **keep left** in "Tell the cart". The cart obeys, whichever driver is chosen.
5. Change **Crowd** to Busy and **Driver** to Bug2 to see a harder walk.
6. Press the compare button to replay your last 20 seconds with all three drivers side by side.

## Shopping list (20 seconds)

1. Open the shopping list and type **vegetable curry**. The list comes from a recipe, with no AI.
2. Press **Use this list**. Pins appear on the shelves and a dashed route joins them.
3. Walk to an item and press **E** to pick it.
4. Try something that is not a recipe, such as **a summer picnic**. A free AI model suggests items, and anything the store does not sell is listed as missing. Each visitor gets 5 of these an hour; when the day's free answers are used up, recipes still work.

## Camera (30 seconds)

1. Open **Camera**. Nothing starts until you choose.
2. Choose **Use my camera**, or **Use the sample clip** if you would rather not. Video stays on your device.
3. Stand about 2 m away and press **I'm 2 m away**. Raise one arm to follow, both to pause.
4. The floor view shows where the cart would drive to keep 1.2 m from you.

## Results

Open **Results** to see how each driver did on 300 walks it was never tuned on, with 95% ranges. The replay links open the walks where a driver lost the shopper.

## Run it yourself

```bash
git clone https://github.com/sagarneeli/cart-robot-simulator.git
cd cart-robot-simulator
docker compose up --build --wait
```

Then open http://localhost:3000.
