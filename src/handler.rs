use std::marker::PhantomData;

pub trait Handler<I> {
    type Output;
    type Error;

    fn handle(&self, input: I) -> Result<Self::Output, Self::Error>;
}

impl<F, I, O, E> Handler<I> for F
where
    F: Fn(I) -> Result<O, E>,
{
    type Output = O;
    type Error = E;

    fn handle(&self, input: I) -> Result<Self::Output, Self::Error> {
        self(input)
    }
}

impl<I> Handler<I> for () {
    type Output = I;
    type Error = I;

    fn handle(&self, input: I) -> Result<Self::Output, Self::Error> {
        Ok(input)
    }
}

#[repr(transparent)]
#[derive(Clone)]
pub struct Single<H, E>(H, PhantomData<E>);

impl<H, E> Single<H, E> {
    pub fn new(handler: H) -> Single<H, E> {
        Single(handler, PhantomData)
    }

    pub fn then<I, N>(self, handler: N) -> Chain<(H, N), E>
    where
        H: Handler<I>,
        N: Handler<H::Output>,
    {
        Chain::new((self.0, handler))
    }
}

impl<H, I, E> Handler<I> for Single<H, E>
where
    H: Handler<I>,
    H::Error: Into<E>,
{
    type Output = H::Output;
    type Error = E;

    fn handle(&self, input: I) -> Result<Self::Output, Self::Error> {
        self.0.handle(input).map_err(Into::into)
    }
}

#[repr(transparent)]
#[derive(Clone)]
pub struct Chain<H, E>(H, PhantomData<E>);

impl<H, E> Chain<H, E> {
    pub fn new(handler: H) -> Chain<H, E> {
        Chain(handler, PhantomData)
    }

    pub fn then<I, N>(self, handler: N) -> Chain<(H, N), E>
    where
        H: Handler<I>,
        N: Handler<H::Output>,
    {
        Chain::new((self.0, handler))
    }
}

impl<H0, H1, I, E> Handler<I> for Chain<(H0, H1), E>
where
    H0: Handler<I>,
    H1: Handler<H0::Output>,
    H0::Error: Into<E>,
    H1::Error: Into<E>,
{
    type Output = H1::Output;
    type Error = E;

    fn handle(&self, input: I) -> Result<Self::Output, Self::Error> {
        match self.0.0.handle(input).map_err(Into::into) {
            Ok(output) => self.0.1.handle(output).map_err(Into::into),
            Err(error) => Err(error),
        }
    }
}
